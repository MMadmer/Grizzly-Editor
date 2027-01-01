-- What the forms of the module's tabs share in Russian (docs/UI_DESIGN.md, section 9; the glossary is
-- the kit's, gz-ui/src/i18n/ru.lua): the pickers, the problems drawer, the words several tabs say.
return {
  i18n = 1,
  lang = "ru",

  -- Characters: the list
  { "Template", "Шаблон" },
  { "{n} {n:file does|files do} not read", "Не читается: {n} {n:файл|файла|файлов}" },
  { "Pick one in the list, or add one with +.", "Выберите персонажа в списке или добавьте кнопкой +." },

  -- Characters: the toolbar and the questions
  { "Not deleted: {e}", "Не удалено: {e}" },

  -- Characters: the form's header
  { "Changed on disk too: {n} {n:value|values}. The form keeps its own; Take Theirs takes the file's.", "Изменено и на диске: {n} {n:значение|значения|значений}. Форма сохраняет свои; «Взять с диска» берёт значения файла." },

  -- Characters: Identity, Name and Bio, Appearance
  { "Identity", "Идентификация" },
  { "Name ({language})", "Имя ({language})" },
  { "Left empty, the game shows the name in the language that stands in for this one.", "Если оставить пустым, игра покажет имя на языке, который заменяет этот." },
  { "From {base}: {value}", "Из {base}: {value}" },
  { "From the base", "Из основы" },
  { "From {base}", "Из {base}" },
  { "Not set", "Не задано" },

  -- Characters: Profile, Dialogs, Starting Kit, Trade
  { "Community", "Группировка" },
  { "Starting Kit", "Стартовое снаряжение" },
  { "Add Item", "Добавить предмет" },
  { "from {base}", "из {base}" },
  { "Pick an item...", "Выберите предмет…" },
  { "Trade", "Торговля" },
  { "h", "ч" },
  { "Stock", "Ассортимент" },
  { "Chance", "Вероятность" },

  -- Characters: the preview beside the form
  { "In the Game", "В игре" },
  { "No name", "Без имени" },

  -- the pickers and the portrait gallery
  { "The linked game's lists are being read", "Читаются списки связанной игры" },
  { "'{value}' is not in the linked game or the project: kept as written", "«{value}» нет ни в связанной игре, ни в проекте: сохранено как написано" },
  { "Type to filter", "Введите для фильтра" },
  { "Nothing matches.", "Ничего не найдено." },
  { "{name}  (not in the linked game)", "{name}  (нет в связанной игре)" },
  { "The linked game lists no trade categories.", "Связанная игра не объявляет торговых категорий." },

  -- the problems drawer
  { "Hide the problems", "Скрыть проблемы" },
  { "Show the problems", "Показать проблемы" },
  { "Problems: none", "Проблемы: нет" },
  { "Problems: {errors} {errors:error|errors}, {warnings} {warnings:warning|warnings}", "Проблемы: {errors} {errors:ошибка|ошибки|ошибок}, {warnings} {warnings:предупреждение|предупреждения|предупреждений}" },

  -- World Rules: the Player Start and the Starting Kit
  { "{n} {n:item|items}", "{n} {n:предмет|предмета|предметов}" },

  -- the characters' problems (gz-characters), after their place
  { "Made by a newer Grizzly Editor ({header} = {n}; this one reads up to {version}): update the editor to open it.", "Создан более новым Grizzly Editor ({header} = {n}; этот читает до {version}): обновите редактор, чтобы открыть его." },
  { "Line {line}: {why}.", "Строка {line}: {why}." },
  { "File too large.", "Файл слишком большой." },
  { "Read error.", "Ошибка чтения." },
  { "Cannot open file.", "Не удалось открыть файл." },

  -- a model the project holds itself, in the pickers
  { "{name}  ({id})", "{name}  ({id})", ctx = "world" },
  { "the project's", "из проекта" },

  -- Items: the list, the form and the preview (docs/UI_DESIGN.md, "Items")
  { "Id", "ID" },

  -- Economy: the module's traders, loot tables and recipes (docs/UI_DESIGN.md, "Economy")
  { "Not saved: {e}", "Не сохранено: {e}" },
}
