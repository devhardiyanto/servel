<?php
// Stub minimal Symfony VarDumper untuk menguji Echo_ (Also show dumps in the page).
namespace Illuminate\Support { class ServiceProvider { public $app; function __construct($app){$this->app=$app;} } }
namespace Symfony\Component\VarDumper\Cloner { class Data { public $v; public $ctx=[]; function __construct($v){$this->v=$v;} function withContext($c){$d=clone $this;$d->ctx=$c;return $d;} } class VarCloner { function cloneVar($v){ return new Data($v);} } }
namespace Symfony\Component\VarDumper\Dumper\ContextProvider { interface ContextProviderInterface { function getContext(): ?array; } class SourceContextProvider {} class CliContextProvider {} class RequestContextProvider { function __construct($s){} } }
namespace Symfony\Component\VarDumper\Dumper {
  class ServerDumper { public static $got=[]; public $host; function __construct($h,$w,$p){$this->host=$h; ServerDumper::$got[]='providers:'.implode(',',array_keys($p));} function dump($d){ ServerDumper::$got[]='server:'.json_encode($d->v).':'.$this->host; } }
  class HtmlDumper { function dump($d){ echo "HTML:".json_encode($d->v)."\n"; } }
  class CliDumper { function dump($d){ echo "CLI:".json_encode($d->v)."\n"; } }
}
namespace Symfony\Component\VarDumper { class VarDumper { public static $h; static function setHandler($h){ self::$h=$h; } static function dump($v,$l=null){ (self::$h)($v,$l); } } }
namespace {
  require $argv[1];
  $_SERVER['VAR_DUMPER_FORMAT']='tcp://127.0.0.1:9';
  $_SERVER['KOVA_DUMPS_ECHO']='1';
  \Kova\Inspector\Echo_::install('tcp://127.0.0.1:9', true);
  \Symfony\Component\VarDumper\VarDumper::dump(['a'=>1]);
  echo implode("\n", \Symfony\Component\VarDumper\Dumper\ServerDumper::$got), "\n";
}
