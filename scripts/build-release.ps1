# Сборка релиза с подписью для автообновления.
# Ключ и пароль лежат в %USERPROFILE%\.tauri и в репозиторий не попадают.
$ErrorActionPreference = "Stop"

$key = Join-Path $env:USERPROFILE ".tauri\anix.key"
$pwFile = Join-Path $env:USERPROFILE ".tauri\anix.key.password"
if (!(Test-Path $key) -or !(Test-Path $pwFile)) {
  throw "Нет ключа подписи: $key"
}

$env:TAURI_SIGNING_PRIVATE_KEY = $key
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content $pwFile -Raw).Trim()

npm run tauri build -- --config src-tauri/tauri.updater.conf.json
if ($LASTEXITCODE -ne 0) {
  throw "Сборка завершилась с ошибкой: $LASTEXITCODE"
}

Write-Output "Готово. Подписанный установщик и .sig — в src-tauri\target\release\bundle\nsis\."
