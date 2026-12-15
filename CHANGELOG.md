# Changelog

## 0.2.0

The companion seeks drops up to six blocks away and makes a chewing sound on pickup. It returns automatically even after chunk unload. **When the companion dies, its contents drop on the ground.**

Спутник ищет выпавшие вещи в радиусе шести блоков и подбегает к ним. При подборе слышны хруст и щелчок крышки. Если спутник отстал или остался в выгруженном чанке, он сам возвращается. **При гибели сундука всё содержимое выпадает на землю.**

## 0.1.5

Fixed `E_NATIVE_FEATURES` in Horizon Launcher 0.2.110. SDK test features are enabled only by the test command.

Исправлена ошибка сборки `E_NATIVE_FEATURES` в Horizon Launcher 0.2.110. Тестовые функции SDK теперь включаются только командой запуска тестов.

## 0.1.4

A quick drag waits for the server to confirm the held stack. Closing the window cancels pending placement. Open cargo refreshes when its contents change elsewhere.

Быстрое перетаскивание теперь ждёт подтверждения сервера. После закрытия окна отложенный перенос отменяется. Если содержимое изменилось извне, открытый багаж обновляется автоматически.

## 0.1.3

Rebuilt for Horizon Stable `7ec3f5b` with the official SDK. Replace the old package and rebuild the instance.

Переход на Horizon Stable от 13 декабря 2026 года. Замени старый файл и пересобери экземпляр. Формат сохранений не изменился.

## 0.1.2

The server now handles clicks, split stacks, Shift-click, hotbar swaps and drag distribution in a single transaction per gesture. Existing inventories stay with their owners.

Сервер обрабатывает перенос, разделение стопок, Shift-клик, обмен с хотбаром и распределение по ячейкам. Сохранённые вещи остаются у владельца.

## 0.1.1

A six-legged chest with 27 slots that follows its owner and collects nearby items. This patch fixes the cat-shaped fallback model.

Исправлена подмена модели ходячего сундука кошкой. Для вызова уже созданного спутника используй `/baggage call`.
