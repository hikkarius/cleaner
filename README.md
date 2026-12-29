# Чистильник

Програма для Windows 11, яка одразу після відкриття показує, що займає місце на дисках, пояснює простими словами, що це за файли, і допомагає безпечно прибрати зайве. Усе видалене йде в Кошик.

Стан: сканує диски, показує карту й найбільші файли, пояснює, що це, і прибирає тимчасове в Кошик. План і журнал: `docs/ARCHITECTURE.md` і `docs/PROJECT_LOG.md`.

## Як встановити

1. Відкрий сторінку [Releases](https://github.com/hikkarius/cleaner/releases) і завантаж `Cleaner_<версія>_x64-setup.exe` з потрібної версії.
2. Запусти його. Windows покаже синє вікно «Windows захистила ваш ПК», бо програма не має цифрового підпису: натисни «Докладніше» → «Однаково запустити».

Щоб повернутися на іншу версію, завантаж інсталятор із її релізу і запусти.

## Для розробки

Потрібні Node.js 22+ і Rust (stable). На Windows більше нічого; на Linux ще бібліотеки WebKitGTK для Tauri.

```
npm install
npm run tauri dev
```

Перевірки, ті самі, що й на GitHub:

```
npm run check && npm test && npm run knip && npm run build
cargo fmt --all --check && cargo clippy --workspace --all-targets && cargo test --workspace && cargo machete
```
