# Собирает latest.json для tauri-plugin-updater из подписанного установщика.
$ErrorActionPreference = "Stop"

$root = Split-Path $PSScriptRoot -Parent
$conf = Get-Content (Join-Path $root "src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json
$version = $conf.version
$repo = "champion3k/anixart-rust"

$setup = Get-ChildItem (Join-Path $root "src-tauri\target\release\bundle\nsis") -Filter "*setup.exe" |
  Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (!$setup) { throw "Установщик не найден. Сначала запусти npm run tauri:release" }

$sigPath = "$($setup.FullName).sig"
if (!(Test-Path $sigPath)) { throw "Нет подписи $sigPath. Сборка была без ключа?" }

$url = "https://github.com/$repo/releases/download/v$version/$($setup.Name)"
$manifest = [ordered]@{
  version   = $version
  notes     = "Anix $version"
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{
    "windows-x86_64-nsis" = [ordered]@{
      signature = (Get-Content $sigPath -Raw).Trim()
      url       = $url
    }
  }
}

$out = Join-Path $root "src-tauri\target\release\bundle\nsis\latest.json"
$manifest | ConvertTo-Json -Depth 6 | Set-Content $out -Encoding UTF8
Write-Output "latest.json: $out"
Write-Output "Загрузи в релиз v${version}: $($setup.Name), $($setup.Name).sig, latest.json"
