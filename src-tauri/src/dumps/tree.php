<?php
// Kova Dumps: pohon nilai dari objek Data VarDumper, untuk tampilan yang bisa
// dibuka-tutup di Kova. Dimuat oleh receiver.php setelah autoload project.
//
// Bentuk simpul (JSON): t = jenis (null, bool, int, float, string, label,
// array, object, resource), k = kunci, kt = jenis kunci (index, key, public,
// protected, private, dynamic, meta), v = nilai, c = kelas atau jenis
// resource, n = jumlah anggota array, len = panjang string, cut = bagian yang
// dipotong, ch = anak, more = anak yang tidak dikirim karena batas, deep =
// anak tidak dikirim karena terlalu dalam, id = handle objek.
//
// Tanda tangan method tanpa tipe parameter supaya cocok dengan VarDumper 4
// sampai 7 (parameter tanpa tipe boleh melebar), dengan `: void`.

use Symfony\Component\VarDumper\Cloner\Cursor;
use Symfony\Component\VarDumper\Cloner\Data;
use Symfony\Component\VarDumper\Cloner\DumperInterface;

final class KovaTreeDumper implements DumperInterface
{
    /** @var array<int, stdClass|null> simpul hash yang sedang dibuka; null = dilewati */
    private $stack = [];
    /** @var stdClass|null */
    private $root = null;
    private $nodes = 0;
    private $maxNodes;
    private $maxDepth;
    private $maxString;

    public function __construct(int $maxNodes = 3000, int $maxDepth = 16, int $maxString = 4000)
    {
        $this->maxNodes = $maxNodes;
        $this->maxDepth = $maxDepth;
        $this->maxString = $maxString;
    }

    /** Pohon dari satu Data, atau null bila gagal. */
    public static function build(Data $data, int $maxNodes = 3000, int $maxDepth = 16, int $maxString = 4000)
    {
        $d = new self($maxNodes, $maxDepth, $maxString);
        try {
            $data->dump($d);
        } catch (\Throwable $e) {
            return null;
        }
        return $d->root;
    }

    public function dumpScalar(Cursor $cursor, $type, $value): void
    {
        $n = new \stdClass();
        switch ($type) {
            case 'NULL':
                $n->t = 'null';
                break;
            case 'boolean':
                $n->t = 'bool';
                $n->v = $value ? 'true' : 'false';
                break;
            case 'integer':
                $n->t = 'int';
                $n->v = (string) $value;
                break;
            case 'double':
                $n->t = 'float';
                if (is_float($value) && is_nan($value)) {
                    $n->v = 'NAN';
                } elseif (is_float($value) && is_infinite($value)) {
                    $n->v = $value > 0 ? 'INF' : '-INF';
                } else {
                    $s = (string) $value;
                    $n->v = (is_float($value) && strpbrk($s, '.eE') === false) ? $s . '.0' : $s;
                }
                break;
            default:
                // 'label', 'const', dan jenis lain dari caster: teks apa adanya.
                $n->t = 'label';
                $n->v = (string) $value;
        }
        $this->add($cursor, $n, false);
    }

    public function dumpString(Cursor $cursor, $str, $bin, $cut): void
    {
        $n = new \stdClass();
        $n->t = 'string';
        $str = (string) $str;
        $len = $bin ? strlen($str) : (function_exists('mb_strlen') ? mb_strlen($str, 'UTF-8') : strlen($str));
        $n->len = $len + max(0, (int) $cut);
        if ($len > $this->maxString) {
            $str = function_exists('mb_substr') && !$bin ? mb_substr($str, 0, $this->maxString, 'UTF-8') : substr($str, 0, $this->maxString);
        }
        $n->v = $str;
        if ($bin) {
            $n->bin = true;
        }
        $shown = $bin ? strlen($str) : (function_exists('mb_strlen') ? mb_strlen($str, 'UTF-8') : strlen($str));
        if ($n->len > $shown) {
            $n->cut = $n->len - $shown;
        }
        $this->add($cursor, $n, false);
    }

    public function enterHash(Cursor $cursor, $type, $class, $hasChild): void
    {
        $n = new \stdClass();
        if ($type === Cursor::HASH_OBJECT) {
            $n->t = 'object';
            $n->c = (string) $class;
            if (!empty($cursor->softRefHandle)) {
                $n->id = (int) $cursor->softRefHandle;
            }
        } elseif ($type === Cursor::HASH_RESOURCE) {
            $n->t = 'resource';
            $n->c = (string) $class;
        } else {
            $n->t = 'array';
            $n->n = (int) $class;
        }
        if ($hasChild) {
            $n->ch = [];
        }
        $open = $this->add($cursor, $n, true);
        if ($open && $hasChild && count($this->stack) >= $this->maxDepth) {
            // Terlalu dalam: anak tidak dikirim, teks CLI tetap lengkap.
            unset($n->ch);
            $n->deep = true;
            $open = false;
        }
        $this->stack[] = $open ? $n : null;
    }

    public function leaveHash(Cursor $cursor, $type, $class, $hasChild, $cut): void
    {
        $n = array_pop($this->stack);
        if ($n instanceof \stdClass && $cut > 0) {
            $n->cut = (int) $cut;
        }
    }

    /** Pasang simpul ke induknya. Mengembalikan true bila simpul dipakai. */
    private function add(Cursor $cursor, \stdClass $n, bool $isHash): bool
    {
        if ($this->root === null && !$this->stack) {
            $this->root = $n;
            $this->nodes++;
            return true;
        }
        $parent = $this->stack ? end($this->stack) : null;
        if (!$parent instanceof \stdClass) {
            return false; // induk dilewati, anaknya juga
        }
        if ($this->nodes >= $this->maxNodes) {
            $parent->more = ($parent->more ?? 0) + 1;
            return false;
        }
        $this->key($cursor, $n);
        if (!empty($cursor->hardRefTo)) {
            $n->ref = (int) $cursor->hardRefTo;
        }
        $parent->ch[] = $n;
        $this->nodes++;
        return true;
    }

    private function key(Cursor $cursor, \stdClass $n): void
    {
        $k = $cursor->hashKey;
        switch ($cursor->hashType) {
            case Cursor::HASH_INDEXED:
                $n->k = (string) $k;
                $n->kt = 'index';
                return;
            case Cursor::HASH_ASSOC:
                $n->k = (string) $k;
                $n->kt = is_int($k) ? 'index' : 'key';
                return;
            case Cursor::HASH_RESOURCE:
                $n->k = (string) $k;
                $n->kt = 'meta';
                return;
        }
        // Objek: kunci properti diberi awalan "\0*\0" (protected),
        // "\0Kelas\0" (private), "\0+\0" (dinamis), "\0~\0" (meta caster).
        $k = (string) $k;
        if ($k !== '' && $k[0] === "\0") {
            $parts = explode("\0", substr($k, 1), 2);
            $n->k = $parts[1] ?? $parts[0];
            switch ($parts[0]) {
                case '+':
                    $n->kt = 'dynamic';
                    break;
                case '*':
                    $n->kt = 'protected';
                    break;
                case '~':
                    $n->kt = 'meta';
                    break;
                default:
                    $n->kt = 'private';
            }
            return;
        }
        $n->k = $k;
        $n->kt = 'public';
    }
}
