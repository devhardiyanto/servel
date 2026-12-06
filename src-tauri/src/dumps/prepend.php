<?php
// Kova Dumps. Dimuat lewat auto_prepend_file oleh ini milik Kova, hanya untuk
// proses yang dijalankan Kova. Tidak mencetak apa pun dan tidak memuat kelas
// apa pun: hanya mengarahkan VarDumper ke penerima Kova, dan (Inspector, AS)
// mengarahkan manifest paket Laravel ke salinan milik Kova yang menambahkan
// provider `kova/inspector`.
//
// Bila penerima tidak mendengar, ServerDumper Symfony jatuh ke dumper biasa,
// jadi dump() tetap tampil di halaman atau terminal seperti tanpa Kova.
(static function () {
    if (isset($_SERVER['VAR_DUMPER_FORMAT'])) {
        return; // pilihan project sendiri menang
    }
    $entry = null;
    $via = 'env';
    $target = getenv('KOVA_DUMPS');
    if (is_string($target) && $target !== '') {
        $entry = [
            'target' => $target,
            'base' => getenv('KOVA_PROJECT') ?: null,
            'packages' => getenv('KOVA_INSPECTOR_PACKAGES') ?: null,
            'services' => getenv('KOVA_INSPECTOR_SERVICES') ?: null,
            'echo' => getenv('KOVA_DUMPS_ECHO') === '1',
            'editor' => getenv('KOVA_EDITOR_LINKS') === '1',
        ];
    } else {
        // ServeCommand Laravel bisa menyaring env worker `php -S`, jadi cari
        // juga di daftar milik Kova berdasarkan folder kerja proses ini.
        $via = 'registry';
        $registry = getenv('KOVA_DUMPS_REGISTRY');
        if (!is_string($registry) || $registry === '') {
            $registry = __DIR__ . DIRECTORY_SEPARATOR . 'projects.json';
        }
        $map = is_file($registry) ? json_decode((string) @file_get_contents($registry), true) : null;
        $dir = getcwd();
        if (is_array($map) && is_string($dir)) {
            for ($i = 0; $i < 4 && $entry === null; $i++) {
                $key = strtolower(str_replace('\\', '/', rtrim($dir, '/\\')));
                if (isset($map[$key])) {
                    // Kova lama menyimpan string target saja.
                    $entry = is_array($map[$key]) ? $map[$key] : ['target' => $map[$key]];
                }
                $up = dirname($dir);
                if ($up === $dir) {
                    break;
                }
                $dir = $up;
            }
        }
    }
    $target = is_array($entry) ? ($entry['target'] ?? null) : null;
    if (!is_string($target) || strpos($target, 'tcp://127.0.0.1:') !== 0) {
        return;
    }
    $_SERVER['VAR_DUMPER_FORMAT'] = $target;
    $_SERVER['KOVA_DUMPS_VIA'] = $via;
    if (!empty($entry['echo'])) {
        // Dibaca provider Inspector: dump dikirim ke Kova dan tetap ditulis
        // ke halaman/terminal.
        $_SERVER['KOVA_DUMPS_ECHO'] = '1';
    }
    if (!empty($entry['editor'])) {
        // Dibaca provider Inspector: link file di halaman error memakai kova://.
        $_SERVER['KOVA_EDITOR_LINKS'] = '1';
    }

    // Inspector: hanya bila manifest paket project sudah ada (dibuat
    // `package:discover`) dan project tidak memakai lokasi cache sendiri.
    // Tanpa manifest asli, salinan Kova akan menghilangkan provider paket.
    $base = $entry['base'] ?? null;
    $packages = $entry['packages'] ?? null;
    $services = $entry['services'] ?? null;
    if (!is_string($base) || !is_string($packages) || !is_string($services)) {
        return;
    }
    if (isset($_SERVER['APP_PACKAGES_CACHE']) || isset($_SERVER['APP_SERVICES_CACHE']) || getenv('APP_PACKAGES_CACHE') !== false) {
        return;
    }
    if (!is_file($base . DIRECTORY_SEPARATOR . 'bootstrap' . DIRECTORY_SEPARATOR . 'cache' . DIRECTORY_SEPARATOR . 'packages.php')) {
        return;
    }
    foreach (['APP_PACKAGES_CACHE' => $packages, 'APP_SERVICES_CACHE' => $services, 'KOVA_INSPECTOR' => '1'] as $k => $v) {
        $_SERVER[$k] = $v;
        $_ENV[$k] = $v;
    }
    $file = __DIR__ . DIRECTORY_SEPARATOR . 'inspector.php';
    spl_autoload_register(static function ($class) use ($file) {
        // Hanya kelas milik Kova; Composer tidak mengenalnya sehingga sampai ke sini.
        if (strpos($class, 'Kova\\Inspector\\') === 0 && is_file($file)) {
            require_once $file;
        }
    });
})();
