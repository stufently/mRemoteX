**Тестовая сборка, не для повседневной работы.** mRemoteX — программа для Windows 10 и 11 (x64), которая открывает SSH-подключения к серверам во вкладках. Это ранняя версия: есть дерево серверов, сохранённые пароли, мастер-пароль, импорт из mRemoteNG и из SSH config, сессии tmux, состояние AI-агентов. Пока держите в ней только тестовые серверы.

**Новое: поиск и ссылки.** `Ctrl+Shift+F` ищет по тексту вкладки, вместе с тем, что ушло вверх. `Ctrl`+щелчок открывает веб-ссылку в браузере; пока `Ctrl` нажат, строка состояния показывает её настоящий адрес. Вкладки PowerShell, cmd и WSL после запуска программы открываются сами. У программы появились значок и номер версии в свойствах файла. Что проверить руками: [docs/stage5-check.md](https://github.com/{repository}/blob/{tag}/docs/stage5-check.md).

**После test.17.** Исправлены замечания: в окне `Agent status…` нет лишней прокрутки, экранный диктор сам произносит итог поиска, `Copy report` показывает, что Windows ответила на число ждущих агентов. Обновлены библиотеки, в том числе та, что рисует окна. Если какое-то окно, меню или кнопка выглядит не так, как раньше, напишите.

**После test.18.** Кнопка `Browse…` для файла ключа открывает папку `.ssh` вашего пользователя, если она есть, а не «Документы». Дальше Windows запоминает папку, где вы выбрали ключ. Если выбрать файл `.pub`, программа возьмёт закрытый ключ рядом с ним и сразу станет входить по ключу. Дерево и свойства прячет и возвращает `Ctrl+Shift+B` или кнопка справа над деревом. Строка быстрого подключения при открытых вкладках спрятана, её открывает `Ctrl+Shift+N`. Тема по умолчанию тёмная. На вкладке всегда видно имя подключения.

**После test.19.** Тёмная тема включается и у тех, кто обновляет прежнюю сборку: раньше программа сама записывала «как в Windows», даже если тему никто не выбирал. Если вы выбирали `Like Windows` сами, выберите ещё раз в `Settings…`.

**После test.20.** Когда сеанс закончился, `Ctrl+D` ещё раз закрывает вкладку: и на сервере, и в локальной оболочке, в любой раскладке. Enter, как и раньше, подключает снова.

**После test.21.** Уведомления в углу экрана приходят и при открытом окне, если агент ждёт в другой вкладке или панели; раньше менялось только число на значке. Щелчок открывает эту вкладку. Если агент сам передал текст вопроса или итога (OSC 7501, в tmux с версии 3.9), он виден в уведомлении. Новое: уведомление, когда агент закончил, и сообщения программ из вкладок (`OSC 9` и `OSC 777`). Оба вида отключаются в `Settings…`. Если уведомлений нет, посмотрите там же: программа покажет, когда их запрещает сама Windows. Что проверить: пункт 12 [docs/stage5-check.md](https://github.com/{repository}/blob/{tag}/docs/stage5-check.md).

**Кто ждёт ответа, после test.21.** Видно, какой агент ждёт ответа. Справа над вкладками появляется жёлтая кнопка с числом: подсказка называет агента и его вкладку или сессию, щелчок ведёт к нему. Ждущая вкладка подкрашена и подчёркнута, а в списке всех вкладок состояние написано словами. Агент во вкладке без tmux получил свою строку под сервером. У свёрнутого сервера или папки щелчок по колокольчику ведёт к тому, кто ждёт внутри.

**Ссылки, после test.21.** `Ctrl`+щелчок открывает, `Ctrl+Shift`+щелчок копирует адрес. Длинный адрес, который Claude или Codex разбил на несколько строк, — одна ссылка: щёлкать можно по любой строке. Если программа собрала его из строк сама, она сначала покажет его целиком и спросит. В сессиях tmux 3.4 и новее, открытых из дерева, работают и слова, за которыми спрятан адрес. `github.com/owner/repo` без `https://` открывается после вопроса.

**После test.22.** Сессию tmux можно закрепить: `Pin` в её меню в дереве. Она встаёт первой под своим сервером и остаётся закреплённой после перезапуска и если сессию создать заново с тем же именем. Сразу видно, где вы: у текущей вкладки синяя полоса сверху, у её строки в дереве такая же слева. Вместо слов `open` и `in use` в дереве значки, слова остались в подсказке. Тёмная тема стала мягче: тёмно-серый вместо чёрного. Что проверить: пункт 14 [docs/stage5-check.md](https://github.com/{repository}/blob/{tag}/docs/stage5-check.md).

**Текст в уведомлениях, после test.22.** Уведомление показывает, что спрашивает Claude, Codex или Qwen, вместе с командой, и чем закончили Claude и Codex. Программа один раз читает это с экрана агента. Тот же текст появляется под сообщением программы (`OSC 9`), если рядом работает агент без хуков. Отключается галочкой `Show what the agent says…` в `Settings…`.

**После test.23.** `F11` разворачивает окно на весь экран, без заголовка и панели задач, и возвращает обратно. Вернуться можно и кнопкой справа над вкладками. Программе в терминале `F11` больше не уходит, а `Shift+F11` уходит. Дерево теперь не меняет ширину вместе с окном. Что проверить: пункт 17 [docs/stage5-check.md](https://github.com/{repository}/blob/{tag}/docs/stage5-check.md).

**Закрепляли программу на панели задач?** Рядом может появиться второй значок. Открепите прежний и закрепите её заново.

**Как запустить.** Скачайте `{zip}`, распакуйте в новую папку и запустите `mRemoteX.exe`. Программа не подписана, поэтому Windows SmartScreen покажет предупреждение: «Подробнее» → «Выполнить в любом случае».

**Обновляете прежнюю сборку?** Сначала закройте программу и скопируйте папку данных. Если у вас test.12 или более ранняя, новая сборка переведёт файл вкладок в новый формат, и прежняя его не откроет. Старый файл остаётся рядом: после test.12 это `session.json.v2`, а с мастер-паролем `vault.mrx.v3`. Перед возвратом на test.12 верните в настройках галочку `Windows notifications from agents and programs` и обе под ней, если снимали их: иначе прежняя сборка сочтёт настройки повреждёнными и возьмёт значения по умолчанию. По той же причине перед возвратом на test.21 или более раннюю верните обе галочки под ней, перед возвратом на test.18 или более раннюю верните дерево на экран, если спрятали его, а перед возвратом на test.19 или более раннюю выберите тему `Dark` или `Light`, если стоит `Like Windows`. **Перед возвратом на test.22 или более раннюю верните галочку `Show what the agent says…`, если снимали её, и снимите все закрепления сессий (`Unpin`) или возвращайтесь вместе с копией папки данных.** Иначе прежняя сборка сочтёт файл вкладок повреждённым, а если включён мастер-пароль — все данные целиком. Как вернуться, написано в пункте 8 [docs/stage4-check.md](https://github.com/{repository}/blob/{tag}/docs/stage4-check.md).

**Нашли ошибку?** Напишите в [Issues](https://github.com/{repository}/issues): что делали, что увидели, какая сборка. Issues видны всем: не указывайте адреса серверов, логины, пароли и ключи и закройте их на снимках экрана.

Лицензии и условия встроенной среды выполнения Microsoft C — в файле `THIRD-PARTY-LICENSES.html` в архиве.

---

**Test build, not for daily work.** mRemoteX is an SSH terminal with tabs for Windows 10 and 11 (x64), an early version with a tree of servers, saved passwords, a master password, import from mRemoteNG and the SSH config, sessions of tmux and the states of AI agents. Use it with test servers for now. Unpack the ZIP and start `mRemoteX.exe`. It is not signed, so Windows SmartScreen warns: "More info" → "Run anyway". Report problems in [Issues](https://github.com/{repository}/issues), without server addresses, logins, passwords or keys.

**New: search and links.** `Ctrl+Shift+F` searches the text of a tab, with its scrollback. `Ctrl`+click opens a web link in the browser; while `Ctrl` is down, the status bar shows its real address. Tabs of PowerShell, cmd and WSL open by themselves after the start. The program has an icon, and a version in the properties of its file. What to check: [docs/stage5-check.md](https://github.com/{repository}/blob/{tag}/docs/stage5-check.md) (in Russian). If the program was pinned to the taskbar and a second icon appears next to it, unpin it and pin it again.

**Since test.17:** `Agent status…` has no second scrollbar, a screen reader says the end of a search by itself, and `Copy report` shows what Windows said to the number of waiting agents. The libraries are updated, also the one that draws the windows: please report a window, a menu or a button that looks wrong.

**Since test.18:** `Browse…` for a key file begins in the folder `.ssh` of your user, if it is there, and not in the documents. After that Windows remembers where you have chosen a key. If you choose a `.pub` file, the program takes the private key next to it, and logs in with the key from then on. `Ctrl+Shift+B` or the button above the tree hides the tree and the properties and brings them back. With tabs open the line for a quick connection is hidden; `Ctrl+Shift+N` opens it. The theme is dark unless you choose another one. A tab always shows the name of its connection.

**Since test.19:** the dark theme also comes to those who update: earlier builds wrote "Like Windows" by themselves, also if nobody had chosen a theme. If you have chosen `Like Windows` yourself, choose it again in `Settings…`.

**Since test.20:** once a session is over, another `Ctrl+D` closes its tab, for a server and for a local shell, in any keyboard layout. Enter still connects again.

**Since test.21:** notifications also come while the window is open, if an agent waits in another tab or pane; before, only the number on the icon changed. A click opens that tab. If the agent itself has sent the text of its question or its result (OSC 7501, in tmux since 3.9), the notification shows it. New: a notification when an agent has finished, and messages of programs in the tabs (`OSC 9` and `OSC 777`). Both can be turned off in `Settings…`, which also says if Windows itself shows no notifications.

**Who waits, since test.21:** you can see which agent waits for you. A yellow button with a number appears over the tabs, on the right: its hint names the agent and its tab or session, and a click goes there. The tab that waits is tinted and underlined, and the list of all tabs says the state in words. An agent in a tab without tmux has its own row under its server. A click on the bell of a closed server or folder goes to the one that waits inside.

**Links, since test.21:** `Ctrl`+click opens a link, `Ctrl+Shift`+click copies its address. A long address that Claude or Codex has broken over several lines is one link: click any of its lines. If mRemoteX has put it together from the lines itself, it shows the whole address and asks first. In sessions of tmux 3.4 and newer opened from the tree, words with an address behind them work too. `github.com/owner/repo` without `https://` opens after a question.

**Since test.22:** a session of tmux can be pinned with `Pin` in its menu in the tree. It stands first under its server and stays pinned after a restart and when a session with the same name is made again. You can see where you are: the tab on the screen has a blue line at the top, and its row in the tree the same line on the left. Icons stand for the words `open` and `in use` in the tree, and the words are in the hint. The dark theme is softer, dark grey instead of black.

**The text of a notification, since test.22:** it shows what Claude, Codex or Qwen asks, with the command, and what Claude or Codex has said last. The program reads this once from the screen of the agent. A message of a program (`OSC 9`) next to an agent without hooks gets it, too. `Show what the agent says…` in `Settings…` turns it off.

**Since test.23:** `F11` makes the window fill the whole screen, without its title and the taskbar, and brings it back. A button over the tabs, on the right, leads back too. A program in the terminal does not get `F11` any more, but it gets `Shift+F11`. The tree keeps its width when the window gets another size.

**Before an update,** close the program and copy the data folder. If you have test.12 or an older build, this one moves the file of the tabs to a new format that the older one does not open. The former file stays next to it: after test.12 it is `session.json.v2`, or `vault.mrx.v3` with a master password. Before you go back to test.12, turn `Windows notifications from agents and programs` and both check boxes under it on again if you have turned them off: otherwise the older build finds the settings damaged and takes the defaults. For the same reason turn both check boxes under it on before you go back to test.21 or older, bring the tree back to the screen before you go back to test.18 or older, if you have hidden it, and before you go back to test.19 or older choose the theme `Dark` or `Light` if it is `Like Windows`. **Before you go back to test.22 or older, turn `Show what the agent says…` on again if you have turned it off and unpin all sessions (`Unpin`), or go back together with the copy of the data folder.** Otherwise the older build finds the file of the tabs damaged, and with a master password all of your data.

The licenses and the terms of the built-in Microsoft C runtime are in `THIRD-PARTY-LICENSES.html` in the ZIP.

- SHA-256: `{sha256}`
- Commit: {commit}
