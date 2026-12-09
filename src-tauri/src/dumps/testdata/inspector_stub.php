<?php
// Uji inspector.php tanpa Laravel: ServiceProvider, app, dispatcher event, dan
// Connection VarDumper diganti stub, lalu event Laravel ditembakkan manual.
// Mencetak batch JSON yang akan dikirim ke penerima. Dipakai test Rust
// `inspector_php_records_a_request`.
//   php inspector_stub.php <inspector.php>
namespace Illuminate\Support {
    class ServiceProvider
    {
        protected $app;
        public function __construct($app) { $this->app = $app; }
    }
}

namespace Symfony\Component\VarDumper\Dumper\ContextProvider {
    interface ContextProviderInterface
    {
        public function getContext(): ?array;
    }
}

namespace Symfony\Component\VarDumper\Cloner {
    class VarCloner
    {
        public function setMaxString($n) {}
        public function cloneVar($v) { return $v; }
    }
}

namespace Symfony\Component\VarDumper\Server {
    class Connection
    {
        public static $sent = [];
        private $ctx;
        public function __construct(string $host, array $providers = []) { $this->ctx = $providers; }
        public function write($data): bool
        {
            $ctx = [];
            foreach ($this->ctx as $k => $p) {
                $ctx[$k] = $p->getContext();
            }
            self::$sent[] = ['context' => $ctx, 'batch' => json_decode($data, true)];
            return true;
        }
    }
}

namespace {
    require $argv[1];

    class FakeEvents
    {
        public $listeners = [];
        public function listen($name, $fn) { $this->listeners[$name][] = $fn; }
        public function fire($name, $event) { foreach ($this->listeners[$name] ?? [] as $fn) { $fn($event); } }
        public function fireWild($name, $payload) { foreach ($this->listeners['composing:*'] ?? [] as $fn) { $fn($name, $payload); } }
    }
    class FakeRequest
    {
        public function getMethod() { return 'GET'; }
        public function getRequestUri() { return '/users?page=2'; }
    }
    class FakeHandler
    {
        public $cbs = [];
        public function reportable($fn) { $this->cbs[] = $fn; }
    }
    class FakeApp implements ArrayAccess
    {
        public $events;
        public $handler;
        public $terminating = [];
        public function __construct() { $this->events = new FakeEvents(); $this->handler = new FakeHandler(); }
        public function runningInConsole() { return false; }
        public function basePath() { return __DIR__; }
        public function bound($k) { return $k === 'request'; }
        public function make($k) { return $this->handler; }
        public function terminating($fn) { $this->terminating[] = $fn; }
        public function offsetExists($k): bool { return true; }
        public function offsetGet($k): mixed { return $k === 'events' ? $this->events : new FakeRequest(); }
        public function offsetSet($k, $v): void {}
        public function offsetUnset($k): void {}
    }

    $_SERVER['VAR_DUMPER_FORMAT'] = 'tcp://127.0.0.1:9912';
    $_SERVER['KOVA_INSPECTOR'] = '1';
    $app = new FakeApp();
    (new Kova\Inspector\InspectorServiceProvider($app))->boot();

    $app->events->fire('Illuminate\Routing\Events\RouteMatched', (object) ['route' => new class {
        public function getActionName() { return 'App\\Http\\Controllers\\UserController@index'; }
        public function getName() { return 'users.index'; }
    }]);
    $app->events->fireWild('composing: users.index', [new class {
        public function name() { return 'users.index'; }
        public function getPath() { return __DIR__ . '/resources/views/users/index.blade.php'; }
        public function getData() { return ['users' => new ArrayObject([1, 2]), 'title' => 'Users', '__env' => null]; }
    }]);
    for ($i = 1; $i <= 3; $i++) {
        $app->events->fire('Illuminate\Database\Events\QueryExecuted', (object) [
            'sql' => 'select * from posts where user_id = ?',
            'bindings' => [$i],
            'time' => 1.5,
            'connectionName' => 'mysql',
        ]);
    }
    $app->events->fire('Illuminate\Log\Events\MessageLogged', (object) ['level' => 'warning', 'message' => 'Slow page']);
    $app->handler->cbs[0](new RuntimeException('Boom'));
    $app->events->fire('Illuminate\Foundation\Http\Events\RequestHandled', (object) ['response' => new class {
        public function getStatusCode() { return 500; }
    }]);
    foreach ($app->terminating as $fn) {
        $fn();
    }
    echo json_encode(Symfony\Component\VarDumper\Server\Connection::$sent, JSON_UNESCAPED_SLASHES), "\n";
}
