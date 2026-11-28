<?php
// Uji tree.php tanpa symfony/var-dumper: kelas Symfony diganti stub kecil
// dengan tanda tangan VarDumper 7 (bertipe, `: void`), lalu urutan panggilan
// Data::dump() diputar ulang. Dipakai test Rust `tree_php_builds_nested_json`.
//   php tree_stub.php <tree.php> [full|small|deep]
namespace Symfony\Component\VarDumper\Cloner {
    class Cursor
    {
        const HASH_INDEXED = 2;
        const HASH_ASSOC = 1;
        const HASH_OBJECT = 4;
        const HASH_RESOURCE = 5;
        public $depth = 0;
        public $hashType;
        public $hashKey;
        public $softRefHandle = 0;
        public $hardRefTo = 0;
    }
    interface DumperInterface
    {
        public function dumpScalar(Cursor $cursor, string $type, string|int|float|bool|null $value): void;
        public function dumpString(Cursor $cursor, string $str, bool $bin, int $cut): void;
        public function enterHash(Cursor $cursor, int $type, string|int|null $class, bool $hasChild): void;
        public function leaveHash(Cursor $cursor, int $type, string|int|null $class, bool $hasChild, int $cut): void;
    }
    class Data
    {
        public $calls;
        public function __construct(array $calls) { $this->calls = $calls; }
        public function dump(DumperInterface $d): void
        {
            foreach ($this->calls as $c) {
                $cur = new Cursor();
                $cur->hashType = $c[1];
                $cur->hashKey = $c[2];
                if (isset($c['handle'])) {
                    $cur->softRefHandle = $c['handle'];
                    unset($c['handle']);
                }
                $m = $c[0];
                $d->$m($cur, ...array_slice($c, 3));
            }
        }
    }
}

namespace {
    use Symfony\Component\VarDumper\Cloner\Cursor;
    use Symfony\Component\VarDumper\Cloner\Data;

    require $argv[1];
    $A = Cursor::HASH_ASSOC;
    $O = Cursor::HASH_OBJECT;
    $I = Cursor::HASH_INDEXED;
    // ['id' => 42, 'user' => App\User {+name: "Ana", #secret: null, -id: 7},
    //  'roles' => ['admin', 'xxx...'], 'ratio' => 1.0]
    $calls = [
        ['enterHash', null, null, $A, 4, true],
        ['dumpScalar', $A, 'id', 'integer', 42],
        ['enterHash', $A, 'user', $O, 'App\\User', true, 'handle' => 12],
        ['dumpString', $O, 'name', 'Ana', false, 0],
        ['dumpScalar', $O, "\0*\0secret", 'NULL', null],
        ['dumpScalar', $O, "\0App\\User\0id", 'integer', 7],
        ['leaveHash', $A, 'user', $O, 'App\\User', true, 0],
        ['enterHash', $A, 'roles', $I, 2, true],
        ['dumpString', $I, 0, 'admin', false, 0],
        ['dumpString', $I, 1, str_repeat('x', 50), false, 10],
        ['leaveHash', $A, 'roles', $I, 2, true, 3],
        ['dumpScalar', $A, 'ratio', 'double', 1.0],
        ['leaveHash', null, null, $A, 4, true, 0],
    ];
    $mode = $argv[2] ?? 'full';
    if ($mode === 'small') {
        $tree = KovaTreeDumper::build(new Data($calls), 4, 16, 20);
    } elseif ($mode === 'deep') {
        $tree = KovaTreeDumper::build(new Data($calls), 3000, 1, 20);
    } else {
        $tree = KovaTreeDumper::build(new Data($calls), 3000, 16, 20);
    }
    echo json_encode($tree, JSON_UNESCAPED_SLASHES), "\n";
}
