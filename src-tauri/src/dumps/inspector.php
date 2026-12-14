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

require_once __DIR__ . '/recorder.php';

/** Penanda batch Inspector di konteks Connection (dibaca receiver.php). */
final class KovaContext implements \Symfony\Component\VarDumper\Dumper\ContextProvider\ContextProviderInterface
{
    public function getContext(): ?array
    {
        return ['inspector' => 1];
    }
}
