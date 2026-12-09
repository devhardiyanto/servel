<?php
// Kova Inspector (AS). Dimuat lewat autoloader milik prepend.php saat Laravel
// mendaftarkan provider paket `kova/inspector` dari manifest paket milik Kova
// (APP_PACKAGES_CACHE), jadi project tidak perlu service provider sendiri.
//
// Per request (atau per job di queue worker) mencatat query, job, mail, log,
// dan exception, lalu mengirim satu batch JSON ke penerima Dumps lewat
// Connection VarDumper dengan konteks `kova`. Tidak pernah melempar error ke
// app: semua kegagalan diam.

namespace Kova\Inspector;

use Illuminate\Support\ServiceProvider;

final class InspectorServiceProvider extends ServiceProvider
{
    public function register()
    {
    }

    public function boot()
    {
        // Link file di halaman error Laravel membuka Kova (kova://open?file=..&line=..),
        // kecuali project sudah memilih editor sendiri di config/app.php.
        try {
            if (($_SERVER['KOVA_EDITOR_LINKS'] ?? getenv('KOVA_EDITOR_LINKS')) === '1' && $this->app->bound('config') && $this->app['config']->get('app.editor') === null) {
                $this->app['config']->set('app.editor', 'kova');
            }
        } catch (\Throwable $e) {
            // Tanpa link Kova; halaman error tetap tampil.
        }
        $target = $_SERVER['VAR_DUMPER_FORMAT'] ?? null;
        if (($_SERVER['KOVA_INSPECTOR'] ?? '') !== '1' || !is_string($target) || strpos($target, 'tcp://127.0.0.1:') !== 0) {
            return;
        }
        try {
            if (($_SERVER['KOVA_DUMPS_ECHO'] ?? '') === '1') {
                Echo_::install($target, $this->app->runningInConsole());
            }
        } catch (\Throwable $e) {
            // Dump tetap jalan lewat ServerDumper bawaan.
        }
        try {
            Recorder::start($this->app, substr($target, strlen('tcp://')));
        } catch (\Throwable $e) {
            // Inspector tidak boleh mengganggu app.
        }
    }
}

/**
 * "Also show dumps in the page": handler VarDumper yang mengirim dump ke Kova
 * (ServerDumper, konteks sama dengan bawaan Symfony) lalu tetap menulisnya
 * ke halaman (HtmlDumper) atau terminal (CliDumper). Dipasang setelah Laravel
 * selesai mendaftarkan dumper-nya, jadi handler ini yang dipakai.
 */
final class Echo_
{
    public static function install(string $target, bool $console): void
    {
        $ns = 'Symfony\\Component\\VarDumper\\';
        foreach (['VarDumper', 'Cloner\\VarCloner', 'Dumper\\ServerDumper', 'Dumper\\HtmlDumper', 'Dumper\\CliDumper', 'Dumper\\ContextProvider\\SourceContextProvider'] as $c) {
            if (!class_exists($ns . $c)) {
                return;
            }
        }
        $providers = [];
        if (!$console && class_exists('Symfony\\Component\\HttpFoundation\\RequestStack') && class_exists($ns . 'Dumper\\ContextProvider\\RequestContextProvider')) {
            $stack = new \Symfony\Component\HttpFoundation\RequestStack();
            $stack->push(\Symfony\Component\HttpFoundation\Request::createFromGlobals());
            $providers['request'] = new \Symfony\Component\VarDumper\Dumper\ContextProvider\RequestContextProvider($stack);
        }
        if ($console && class_exists($ns . 'Dumper\\ContextProvider\\CliContextProvider')) {
            $providers['cli'] = new \Symfony\Component\VarDumper\Dumper\ContextProvider\CliContextProvider();
        }
        $providers['source'] = new \Symfony\Component\VarDumper\Dumper\ContextProvider\SourceContextProvider();
        $server = new \Symfony\Component\VarDumper\Dumper\ServerDumper($target, null, $providers);
        $local = $console ? new \Symfony\Component\VarDumper\Dumper\CliDumper() : new \Symfony\Component\VarDumper\Dumper\HtmlDumper();
        $cloner = new \Symfony\Component\VarDumper\Cloner\VarCloner();
        \Symfony\Component\VarDumper\VarDumper::setHandler(static function ($var, ?string $label = null) use ($cloner, $server, $local) {
            $data = $cloner->cloneVar($var);
            if ($label !== null && $label !== '' && method_exists($data, 'withContext')) {
                $data = $data->withContext(['label' => $label]);
            }
            $server->dump($data);
            $local->dump($data);
        });
    }
}

final class Recorder
{
    /** Batas per batch supaya request besar tidak membanjiri Kova. */
    const MAX_EVENTS = 400;
    const MAX_TEXT = 4000;

    private static $host;
    private static $app;
    private static $events = [];
    private static $dropped = 0;
    private static $started;
    private static $request;
    private static $status;
    private static $sent = false;
    private static $jobStarted = [];
    private static $mailStarted = [];
    private static $base = '';

    public static function start($app, string $host): void
    {
        self::$host = $host;
        self::$app = $app;
        self::$started = defined('LARAVEL_START') ? LARAVEL_START : microtime(true);
        $base = method_exists($app, 'basePath') ? (string) $app->basePath() : '';
        self::$base = $base === '' ? "\0" : rtrim(str_replace('\\', '/', $base), '/') . '/';
        if (!$app->runningInConsole()) {
            $req = $app->bound('request') ? $app['request'] : null;
            self::$request = $req ? self::describe($req) : null;
        }
        $events = $app['events'];

        $events->listen('Illuminate\Database\Events\QueryExecuted', static function ($e) {
            $bindings = [];
            foreach ((array) $e->bindings as $b) {
                $bindings[] = self::scalar($b);
            }
            $q = [
                'sql' => self::cut((string) $e->sql),
                'bindings' => array_slice($bindings, 0, 50),
                'ms' => round((float) $e->time, 2),
                'connection' => $e->connectionName ?? null,
            ];
            // NB1: baris kode app yang menjalankan query (untuk Open line).
            $origin = self::origin();
            if ($origin) {
                $q['file'] = $origin[0];
                $q['line'] = $origin[1];
            }
            self::add('query', $q);
        });

        // NB2: view yang dirender dan data yang dikirim ke tiap view.
        $events->listen('composing:*', static function ($event, $payload = null) {
            $view = is_array($payload) ? ($payload[0] ?? null) : $payload;
            if (!is_object($view) || !method_exists($view, 'name')) {
                return;
            }
            $data = [];
            try {
                foreach ((array) $view->getData() as $k => $v) {
                    if (in_array($k, ['__env', 'app', 'errors'], true) || count($data) >= 20) {
                        continue;
                    }
                    $data[(string) $k] = self::describeValue($v);
                }
            } catch (\Throwable $e) {
            }
            $path = method_exists($view, 'getPath') ? (string) $view->getPath() : '';
            self::add('view', ['name' => (string) $view->name(), 'file' => self::relative($path), 'data' => $data]);
        });

        // NB3: route dan controller (akhir fase boot di timeline).
        $events->listen('Illuminate\Routing\Events\RouteMatched', static function ($e) {
            $r = $e->route ?? null;
            if (!is_object($r)) {
                return;
            }
            $action = method_exists($r, 'getActionName') ? (string) $r->getActionName() : '';
            $action = preg_replace('/^App\\\\Http\\\\Controllers\\\\/', '', $action);
            self::add('route', ['name' => method_exists($r, 'getName') ? $r->getName() : null, 'action' => $action]);
            if (is_array(self::$request)) {
                self::$request['action'] = $action;
            }
        });

        $events->listen('Illuminate\Queue\Events\JobProcessing', static function ($e) {
            self::$jobStarted[spl_object_id($e->job)] = microtime(true);
            // Queue worker: tiap job satu batch, dimulai bersih.
            if (self::$app->runningInConsole()) {
                self::reset();
                self::$request = ['job' => self::jobName($e->job), 'queue' => $e->job->getQueue()];
            }
        });
        $events->listen('Illuminate\Queue\Events\JobProcessed', static function ($e) {
            self::job($e, 'processed', null);
        });
        $events->listen('Illuminate\Queue\Events\JobFailed', static function ($e) {
            self::job($e, 'failed', $e->exception ?? null);
        });

        $events->listen('Illuminate\Mail\Events\MessageSending', static function ($e) {
            self::$mailStarted[] = microtime(true);
        });
        $events->listen('Illuminate\Mail\Events\MessageSent', static function ($e) {
            $m = $e->message ?? null;
            $subject = is_object($m) && method_exists($m, 'getSubject') ? (string) $m->getSubject() : '';
            $to = [];
            if (is_object($m) && method_exists($m, 'getTo')) {
                foreach ((array) $m->getTo() as $k => $a) {
                    // Symfony Address atau array lama SwiftMailer (alamat => nama).
                    $to[] = is_object($a) && method_exists($a, 'getAddress') ? $a->getAddress() : (is_string($k) ? $k : (string) $a);
                }
            }
            $start = array_pop(self::$mailStarted);
            self::add('mail', [
                'subject' => self::cut($subject),
                'to' => array_slice($to, 0, 10),
                'ms' => $start ? round((microtime(true) - $start) * 1000, 2) : null,
            ]);
        });

        $events->listen('Illuminate\Log\Events\MessageLogged', static function ($e) {
            self::add('log', ['level' => (string) $e->level, 'message' => self::cut((string) $e->message)]);
        });

        $events->listen('Illuminate\Foundation\Http\Events\RequestHandled', static function ($e) {
            if (isset($e->response) && method_exists($e->response, 'getStatusCode')) {
                self::$status = $e->response->getStatusCode();
            }
        });

        // Exception yang dilaporkan app (Handler::reportable, Laravel 8+).
        try {
            $handler = $app->make('Illuminate\Contracts\Debug\ExceptionHandler');
            if (method_exists($handler, 'reportable')) {
                $handler->reportable(static function (\Throwable $e) {
                    self::add('exception', [
                        'class' => get_class($e),
                        'message' => self::cut($e->getMessage()),
                        'file' => $e->getFile(),
                        'line' => $e->getLine(),
                    ]);
                });
            }
        } catch (\Throwable $e) {
        }

        if (method_exists($app, 'terminating')) {
            $app->terminating(static function () {
                self::flush();
            });
        }
        // dd() dan exit: terminating tidak terpanggil.
        register_shutdown_function(static function () {
            self::flush();
        });
    }

    /** Request untuk daftar, Copy as curl dan Replay (NB3, NB4). Body dibatasi, file tidak ikut. */
    private static function describe($req): array
    {
        $r = ['method' => $req->getMethod(), 'uri' => $req->getRequestUri()];
        try {
            $r['url'] = $req->getSchemeAndHttpHost() . $req->getRequestUri();
            $headers = [];
            foreach ($req->headers->all() as $k => $vals) {
                if (in_array($k, ['cookie', 'content-length', 'host'], true) || count($headers) >= 40) {
                    continue;
                }
                $headers[$k] = self::cut(implode(', ', (array) $vals), 2000);
            }
            $r['headers'] = $headers;
            $cookies = [];
            foreach ($req->cookies->all() as $k => $v) {
                if (is_string($v) && count($cookies) < 30) {
                    $cookies[(string) $k] = self::cut($v, 4000);
                }
            }
            $r['cookies'] = $cookies;
            if (!in_array($r['method'], ['GET', 'HEAD', 'OPTIONS'], true)) {
                $raw = (string) $req->getContent();
                $r['contentType'] = (string) $req->headers->get('content-type', '');
                if (strlen($raw) <= 65536 && stripos($r['contentType'], 'multipart/') === false) {
                    $r['body'] = $raw;
                } else {
                    $r['bodySkipped'] = strlen($raw) > 65536 ? 'larger than 64 KB' : 'file upload';
                }
                $r['fields'] = array_slice(array_keys((array) $req->request->all()), 0, 30);
            }
            $r['replay'] = $req->headers->get('x-kova-replay') === '1';
        } catch (\Throwable $e) {
        }
        return $r;
    }

    /** Frame pertama di kode app (bukan vendor) yang memanggil query. */
    private static function origin(): ?array
    {
        foreach (debug_backtrace(DEBUG_BACKTRACE_IGNORE_ARGS, 40) as $f) {
            $file = isset($f['file']) ? str_replace('\\', '/', $f['file']) : '';
            if ($file === '' || strpos($file, '/vendor/') !== false || strpos($file, self::$base) !== 0) {
                continue;
            }
            if (strpos($file, '/storage/framework/') !== false) {
                continue;
            }
            return [substr($file, strlen(self::$base)), (int) ($f['line'] ?? 0)];
        }
        return null;
    }

    private static function relative(string $path): string
    {
        $p = str_replace('\\', '/', $path);
        return strpos($p, self::$base) === 0 ? substr($p, strlen(self::$base)) : $p;
    }

    /** Ringkasan nilai untuk tab Views: tipe, kelas, jumlah, nilai pendek. */
    private static function describeValue($v): string
    {
        if (is_object($v)) {
            $class = get_class($v);
            $short = substr($class, (int) strrpos('\\' . $class, '\\'));
            if ($v instanceof \Countable) {
                return $short . '(' . count($v) . ')';
            }
            return $short;
        }
        if (is_array($v)) {
            $out = [];
            foreach (array_slice($v, 0, 8, true) as $k => $x) {
                $out[] = $k . ' => ' . (is_scalar($x) || $x === null ? var_export($x, true) : gettype($x));
            }
            return 'array(' . count($v) . ')' . ($out ? ' ' . self::cut(implode(', ', $out), 300) : '');
        }
        if (is_string($v)) {
            return "'" . self::cut($v, 80) . "'";
        }
        return var_export($v, true);
    }

    private static function job($e, string $state, $exception): void
    {
        $id = spl_object_id($e->job);
        $ms = isset(self::$jobStarted[$id]) ? round((microtime(true) - self::$jobStarted[$id]) * 1000, 2) : null;
        unset(self::$jobStarted[$id]);
        self::add('job', [
            'name' => self::jobName($e->job),
            'queue' => $e->job->getQueue(),
            'connection' => $e->connectionName ?? null,
            'state' => $state,
            'ms' => $ms,
            'error' => $exception instanceof \Throwable ? self::cut(get_class($exception) . ': ' . $exception->getMessage()) : null,
        ]);
        if (self::$app->runningInConsole()) {
            self::flush();
            self::reset();
        }
    }

    private static function jobName($job): string
    {
        try {
            return method_exists($job, 'resolveName') ? (string) $job->resolveName() : (string) $job->getName();
        } catch (\Throwable $e) {
            return 'job';
        }
    }

    private static function add(string $type, array $data): void
    {
        if (count(self::$events) >= self::MAX_EVENTS) {
            self::$dropped++;
            return;
        }
        $data['type'] = $type;
        $data['at'] = round((microtime(true) - self::$started) * 1000, 2);
        self::$events[] = $data;
    }

    private static function reset(): void
    {
        self::$events = [];
        self::$dropped = 0;
        self::$started = microtime(true);
        self::$sent = false;
        self::$status = null;
    }

    private static function flush(): void
    {
        if (self::$sent || (!self::$events && self::$request === null)) {
            return;
        }
        self::$sent = true;
        $batch = [
            'id' => bin2hex(random_bytes(6)),
            'time' => self::$started,
            'ms' => round((microtime(true) - self::$started) * 1000, 2),
            'request' => self::$request,
            'command' => self::$app->runningInConsole() ? implode(' ', array_slice($_SERVER['argv'] ?? [], 0, 6)) : null,
            'status' => self::$status,
            'events' => self::$events,
            'dropped' => self::$dropped,
        ];
        self::send($batch);
    }

    private static function send(array $batch): void
    {
        try {
            if (!class_exists('Symfony\Component\VarDumper\Server\Connection') || !class_exists('Symfony\Component\VarDumper\Cloner\VarCloner')) {
                return;
            }
            $json = json_encode($batch, JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE | JSON_PARTIAL_OUTPUT_ON_ERROR);
            if (!is_string($json)) {
                return;
            }
            $conn = new \Symfony\Component\VarDumper\Server\Connection(self::$host, ['kova' => new KovaContext()]);
            $cloner = new \Symfony\Component\VarDumper\Cloner\VarCloner();
            $cloner->setMaxString(-1);
            $conn->write($cloner->cloneVar($json));
        } catch (\Throwable $e) {
        }
    }

    private static function scalar($v)
    {
        if (is_null($v) || is_bool($v) || is_int($v) || is_float($v)) {
            return $v;
        }
        if ($v instanceof \DateTimeInterface) {
            return $v->format('Y-m-d H:i:s');
        }
        if (is_string($v)) {
            return preg_match('//u', $v) ? self::cut($v, 200) : '(binary ' . strlen($v) . ' bytes)';
        }
        return is_object($v) ? get_class($v) : gettype($v);
    }

    private static function cut(string $s, int $max = self::MAX_TEXT): string
    {
        return strlen($s) > $max ? substr($s, 0, $max) . '…' : $s;
    }
}

/** Penanda batch Inspector di konteks Connection (dibaca receiver.php). */
final class KovaContext implements \Symfony\Component\VarDumper\Dumper\ContextProvider\ContextProviderInterface
{
    public function getContext(): ?array
    {
        return ['inspector' => 1];
    }
}
