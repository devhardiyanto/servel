<?php
// Kova Profile request. Dimuat stub prepend milik Kova (lihat
// src-tauri/src/profile/mod.rs). Tidak mencetak apa pun. Merekam satu request
// dengan xhprof hanya bila ada penanda armed.json milik Kova; request lain
// hanya membayar satu is_file().
return static function (string $dir): void {
    if (PHP_SAPI === 'cli' || !function_exists('xhprof_enable')) {
        return;
    }
    $armed = $dir . DIRECTORY_SEPARATOR . 'armed.json';
    if (!is_file($armed)) {
        return;
    }
    $cfg = json_decode((string) @file_get_contents($armed), true);
    if (!is_array($cfg) || (int) ($cfg['expires'] ?? 0) < time()) {
        return;
    }
    $id = (string) ($cfg['id'] ?? '');
    if (!preg_match('/^[0-9]{1,20}$/', $id)) {
        return;
    }
    $uri = (string) ($_SERVER['REQUEST_URI'] ?? '/');
    $path = (string) parse_url($uri, PHP_URL_PATH);
    if (!empty($cfg['skipAssets'])
        && preg_match('~(^/(@vite|@fs/|@id/|build/|hot$|favicon\.ico$)|\.(css|js|mjs|map|png|jpe?g|gif|svg|ico|webp|avif|woff2?|ttf|eot)$)~i', $path)) {
        return;
    }
    $prefix = rtrim((string) ($cfg['path'] ?? ''), '*');
    if ($prefix !== '' && strpos($path, $prefix) !== 0) {
        return;
    }
    // Klaim penanda: rename() atomik, jadi hanya satu request yang merekam.
    $claim = $dir . DIRECTORY_SEPARATOR . 'claimed-' . getmypid() . '-' . mt_rand() . '.json';
    if (!@rename($armed, $claim)) {
        return;
    }
    @unlink($claim);
    $started = microtime(true);
    $flags = defined('XHPROF_FLAGS_MEMORY') ? XHPROF_FLAGS_MEMORY : 0;
    xhprof_enable($flags);
    register_shutdown_function(static function () use ($dir, $id, $uri, $started): void {
        // Didaftarkan ulang supaya berjalan setelah shutdown function project.
        register_shutdown_function(static function () use ($dir, $id, $uri, $started): void {
            $data = xhprof_disable();
            if (!is_array($data)) {
                $data = [];
            }
            $files = [];
            $seen = 0;
            foreach (array_keys($data) as $edge) {
                $pos = strpos($edge, '==>');
                $sym = $pos === false ? $edge : substr($edge, $pos + 3);
                $sym = preg_replace('/@[0-9]+$/', '', $sym);
                if (isset($files[$sym]) || $seen++ > 4000) {
                    continue;
                }
                $files[$sym] = null;
                try {
                    $ref = null;
                    if (strpos($sym, '::') !== false) {
                        [$class, $method] = explode('::', $sym, 2);
                        if ((class_exists($class, false) || trait_exists($class, false) || interface_exists($class, false))
                            && method_exists($class, $method)) {
                            $ref = new ReflectionMethod($class, $method);
                        }
                    } elseif (function_exists($sym)) {
                        $ref = new ReflectionFunction($sym);
                    }
                    if ($ref !== null && $ref->isUserDefined() && $ref->getFileName()) {
                        $files[$sym] = [$ref->getFileName(), (int) $ref->getStartLine()];
                    }
                } catch (Throwable $e) {
                    // Simbol yang tidak bisa dibaca dilewati.
                }
            }
            $out = [
                'version' => 1,
                'id' => $id,
                'method' => (string) ($_SERVER['REQUEST_METHOD'] ?? 'GET'),
                'uri' => $uri,
                'status' => (int) http_response_code(),
                'time' => time(),
                'ms' => round((microtime(true) - $started) * 1000, 1),
                'php' => PHP_VERSION,
                'xhprof' => (string) phpversion('xhprof'),
                'data' => (object) $data,
                'files' => (object) array_filter($files),
            ];
            $runs = $dir . DIRECTORY_SEPARATOR . 'runs';
            if (!is_dir($runs)) {
                @mkdir($runs, 0777, true);
            }
            $tmp = $runs . DIRECTORY_SEPARATOR . $id . '.tmp';
            $json = json_encode($out, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PARTIAL_OUTPUT_ON_ERROR);
            if (is_string($json) && @file_put_contents($tmp, $json) !== false) {
                @rename($tmp, $runs . DIRECTORY_SEPARATOR . $id . '.json');
            }
        });
    });
};
