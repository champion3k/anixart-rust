# Anix — решения проекта

Клиент Anixart для Windows 10/11. GUI: Tauri 2 + Svelte 5. Ядро: Rust.

## ADR-001: Стек
Статус: принято (2026-12-02)
Контекст: нужен красивый настраиваемый дизайн (эталон yanima.space), быстрый exe, без Electron.
Решение: Tauri 2 (WebView2), фронт Svelte 5 + SvelteKit SPA (adapter-static), ядро Rust.
Следствия: кастомизация через CSS-переменные; exe ~6-10 МБ; нужен WebView2 (есть в Win10/11).

## ADR-002: API
Статус: принято
Контекст: api.anixart.tv мёртв (NXDOMAIN). Рабочие зеркала: api-s.anixsekai.com, api-s2.anixsekai.com, api.anixsekai.com, api.anixart.app.
Решение: клиент `src-tauri/src/anixart.rs`, sticky-зеркало + failover (408/429/5xx/сеть), UA `AnixartApp/10.5-26101718 (Android 9; SDK 28; x86_64; ROG ASUS AI2201_B; ru)`. Список зеркал выносится в конфиг позже (источник: https://raw.githubusercontent.com/AnixHelper/pages/refs/heads/main/urls.json).
Следствия: протокол неофициальный — смена API требует правки клиента.

## ADR-003: Лицензия
Статус: принято
Решение: MIT, чистая реализация по протоколу. Код `anixapi` (GPL-2.0) не копируем, используем только как справочник эндпоинтов.

## ADR-004: Данные и хранение
Статус: принято
Решение: настройки темы — localStorage (позже перенос в %APPDATA%\Anix\settings.json). Токен — в памяти (Rust), позже Windows Credential Manager (крейт keyring). Кеш постеров — WebView2-кеш.

## ADR-005: Плеер (следующий этап)
Решение: hls.js для прямых m3u8; iframe-режим (Kodik/Sibnet) через скрытый webview с oEmbed-подобным разбором; fallback «открыть в браузере».

## Команды
- dev: `npm run tauri dev`
- сборка: `npm run tauri build` (NSIS + exe)

## Статус
- [x] Каркас, тема, навбар, титлбар
- [x] Главная: hero, рейлы, промо-карточки (реальные данные API)
- [x] Каталог с фильтрами (POST /filter/{page})
- [x] Расписание (/schedule)
- [x] Страница релиза
- [x] Вход (POST /auth/signIn), токен в памяти
- [ ] Плеер (ADR-005)
- [ ] Закладки/история (нужен токен)
- [ ] Токен в Credential Manager
- [ ] Комментарии, коллекции, уведомления
- [ ] Иконка приложения, инсталлятор
