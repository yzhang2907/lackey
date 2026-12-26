// The icons of the UI, from Phosphor Icons in the bold weight (MIT). Only the files imported here end
// up in the app.
import appWindow from "@phosphor-icons/core/bold/app-window-bold.svg?raw";
import arrowClockwise from "@phosphor-icons/core/bold/arrow-clockwise-bold.svg?raw";
import arrowCounterClockwise from "@phosphor-icons/core/bold/arrow-counter-clockwise-bold.svg?raw";
import arrowDown from "@phosphor-icons/core/bold/arrow-down-bold.svg?raw";
import arrowLeft from "@phosphor-icons/core/bold/arrow-left-bold.svg?raw";
import arrowRight from "@phosphor-icons/core/bold/arrow-right-bold.svg?raw";
import arrowUp from "@phosphor-icons/core/bold/arrow-up-bold.svg?raw";
import backspace from "@phosphor-icons/core/bold/backspace-bold.svg?raw";
import batteryEmpty from "@phosphor-icons/core/bold/battery-empty-bold.svg?raw";
import batteryFull from "@phosphor-icons/core/bold/battery-full-bold.svg?raw";
import batteryHigh from "@phosphor-icons/core/bold/battery-high-bold.svg?raw";
import batteryLow from "@phosphor-icons/core/bold/battery-low-bold.svg?raw";
import batteryMedium from "@phosphor-icons/core/bold/battery-medium-bold.svg?raw";
import caretDown from "@phosphor-icons/core/bold/caret-down-bold.svg?raw";
import clock from "@phosphor-icons/core/bold/clock-bold.svg?raw";
import command from "@phosphor-icons/core/bold/command-bold.svg?raw";
import dotsNine from "@phosphor-icons/core/bold/dots-nine-bold.svg?raw";
import functionIcon from "@phosphor-icons/core/bold/function-bold.svg?raw";
import keyboard from "@phosphor-icons/core/bold/keyboard-bold.svg?raw";
import lightbulb from "@phosphor-icons/core/bold/lightbulb-bold.svg?raw";
import listNumbers from "@phosphor-icons/core/bold/list-numbers-bold.svg?raw";
import minus from "@phosphor-icons/core/bold/minus-bold.svg?raw";
import mouse from "@phosphor-icons/core/bold/mouse-bold.svg?raw";
import pencilSimple from "@phosphor-icons/core/bold/pencil-simple-bold.svg?raw";
import plus from "@phosphor-icons/core/bold/plus-bold.svg?raw";
import radioButton from "@phosphor-icons/core/bold/radio-button-bold.svg?raw";
import slidersHorizontal from "@phosphor-icons/core/bold/sliders-horizontal-bold.svg?raw";
import stack from "@phosphor-icons/core/bold/stack-bold.svg?raw";
import star from "@phosphor-icons/core/bold/star-bold.svg?raw";
import sun from "@phosphor-icons/core/bold/sun-bold.svg?raw";
import textAa from "@phosphor-icons/core/bold/text-aa-bold.svg?raw";
import x from "@phosphor-icons/core/bold/x-bold.svg?raw";

const FILES = {
  app: appWindow,
  back: arrowLeft,
  backspace: backspace,
  "battery-empty": batteryEmpty,
  "battery-full": batteryFull,
  "battery-high": batteryHigh,
  "battery-low": batteryLow,
  "battery-medium": batteryMedium,
  brightness: sun,
  chevron: caretDown,
  clock: clock,
  close: x,
  combo: command,
  common: star,
  down: arrowDown,
  edit: pencilSimple,
  fkeys: functionIcon,
  halo: radioButton,
  keyboard: keyboard,
  keypad: dotsNine,
  layer: stack,
  left: arrowLeft,
  letters: textAa,
  lights: lightbulb,
  macro: listNumbers,
  minus: minus,
  mouse: mouse,
  plus: plus,
  right: arrowRight,
  settings: slidersHorizontal,
  "turn-left": arrowCounterClockwise,
  "turn-right": arrowClockwise,
  up: arrowUp,
};
export type IconName = keyof typeof FILES;

/** What is inside the <svg> element of each icon, drawn in a 256x256 box. */
export const ICONS = Object.fromEntries(
  Object.entries(FILES).map(([name, svg]) => [name, svg.replace(/^<svg[^>]*>|<\/svg>\s*$/g, "")]),
) as Record<IconName, string>;

/** The battery icon for a charge from 0 to 100. */
export function batteryIcon(percent: number): IconName {
  if (percent <= 5) return "battery-empty";
  if (percent <= 30) return "battery-low";
  if (percent <= 60) return "battery-medium";
  if (percent <= 90) return "battery-high";
  return "battery-full";
}
