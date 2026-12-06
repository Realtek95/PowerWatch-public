# Microsoft Store — MSIX x64

Окремий канал тієї самої версії PowerWatch. Власна перевірка, завантаження й установлення оновлень вимкнені в Rust; кнопка та автоматичний таймер прибрані. Оновлення цього каналу обслуговує Microsoft Store. Звичайна Windows-версія та Android зберігають свої оновлення.

Перед збіркою підготуйте залежності й офлайн-каталог, як для звичайної Windows-версії. Заповніть `StoreIdentity.psd1` точними значеннями свого продукту з Partner Center. Назва пакета та Publisher не є довільними назвами. Для іншого видавця їх потрібно замінити.

З кореня Windows-проєкту:

```powershell
./scripts/Build-Store.ps1
```

Скрипт збирає feature `microsoft-store` з `tauri.microsoftstore.conf.json`, генерує значки з канонічного логотипа, перевіряє й пакує MSIX через Windows SDK MakeAppx. Результат — `.cache/msix/<версія>/`; існуючий MSIX не перезаписується. Для іншого місця результату є `-OutputDirectory`, для повторного пакування вже перевіреного EXE — `-SkipBuild` (з перевіркою хешу/каналу/версії).

Для подання MSIX у Partner Center власний платний сертифікат не потрібний: Microsoft підписує пакет після перевірки. Непідписаний файл не є звичайним локальним установщиком. Для sideload потрібні окремий довірений підпис і процедура приймання; скрипт не встановлює сертифікати й не змінює режим розробника Windows.

## Файли після установки

| Дані | Розташування |
|---|---|
| EXE та значки | Захищений каталог пакета WindowsApps; лише читання |
| SQLite, адреси, налаштування, історія | `ApplicationData.Current.LocalFolder` / `LocalState` |
| Розпаковані адресні довідники | `ApplicationData.Current.LocalCacheFolder/address-catalog` |
| Профіль і кеш WebView2 | `ApplicationData.Current.LocalCacheFolder/WebView2` |

Шляхи отримуються від Windows, не складаються з `C:\Program Files` або папки EXE. База зберігається під час оновлення пакета. Автозапуск використовує постійний StartupTask, а не абсолютний шлях до старої версії. Повне видалення/скидання пакета Windows може видалити його дані. Дані звичайної версії не копіюються автоматично.

Windows 10/11 x64 потребують Microsoft Edge WebView2 Evergreen Runtime. На Windows 11 він постачається з ОС; для чистої/керованої Windows 10 треба перевірити його наявність. MSIX не запускає NSIS-завантажувач runtime; системний WebView2 не є власним оновлювачем PowerWatch. Перевірка MakeAppx не замінює установку на тестовій Windows і сертифікацію Store.

Джерела: [вимоги до MSIX](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-manual-conversion), [підпис для Store](https://learn.microsoft.com/en-us/windows/msix/package/sign-msix-package-guide), [WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution).
