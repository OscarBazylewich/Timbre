// The page's base components (plan 1.5, lib\ui), in the demos' look (theme\controls.css).

export { default as Bubble } from "./Bubble.svelte";
export { default as BubbleLayer } from "./BubbleLayer.svelte";
export { default as Button } from "./Button.svelte";
export { default as Card } from "./Card.svelte";
export { default as Check } from "./Check.svelte";
export { default as Dialog } from "./Dialog.svelte";
export { default as EmptyText } from "./EmptyText.svelte";
export { default as Field } from "./Field.svelte";
export { default as Fold } from "./Fold.svelte";
export { default as Footer } from "./Footer.svelte";
export { default as Icon } from "./Icon.svelte";
export { default as InfoMark } from "./InfoMark.svelte";
export { default as LongSelect } from "./LongSelect.svelte";
export { default as Menu } from "./Menu.svelte";
export { default as MessageLine } from "./MessageLine.svelte";
export { default as NameDialog } from "./NameDialog.svelte";
export { default as NumberBox } from "./NumberBox.svelte";
export { default as Radio } from "./Radio.svelte";
export { default as ScrollArea } from "./ScrollArea.svelte";
export { default as Segmented } from "./Segmented.svelte";
export { default as Select } from "./Select.svelte";
export { default as Table } from "./Table.svelte";
export { default as Tabs } from "./Tabs.svelte";
export { default as WarningBar } from "./WarningBar.svelte";

export { bubbleLayer, bubbleWords, closeBubble, say, showInfo, tell, undoMessage, watching } from "./bubbles.svelte";
export { askText, type AskText } from "./dialog";
export { inView, isShown, isTyping } from "./dom";
export { enterPresses } from "./enter";
export { ICON_NAMES, type IconName } from "./icons";
export { type MenuAnchor, type MenuEntry, type MenuItem } from "./menu";
export { READ_MS, SAID_MS, UNDO_MS, messageMs } from "./message";
export { anyPopupOpen, inPopup } from "./popups";
export { SEARCH_FROM, naturalCompare, naturalKey, sortItems, type SelectItem } from "./select";
export { type TabItem } from "./tablist";
export { tip } from "./tooltip";
export { plainText, readerName, type Link, type Words } from "./words";
