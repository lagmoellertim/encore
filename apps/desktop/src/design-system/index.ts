// After Hours — the UI kit for every new screen. Rules: UI/UX Guidelines (doc-5). Catalog: Design System (doc-6).
import './tokens.css';
import './after-hours.css';

export * from './lib';
export * from './colorBlend';
export { InputDeviceProvider, useInputDevice, useDevice } from './InputDevice';

// Foundations
export { Icon, iconNames, type IconName, type IconProps } from './components/foundations';
// Input
export { InputGlyph, HintBar, type InputGlyphProps, type Hint, type HintBarProps } from './components/input';
// Actions
export { Button, IconButton, type ButtonProps, type IconButtonProps } from './components/actions';
// Navigation
export { TabBar, LetterRail, SideNav, ShelfBar, type TabBarProps, type LetterRailProps, type SideNavProps, type ShelfBarProps } from './components/navigation';
// Songs
export {
  SongArt, SongTile, SongRow, Tag, DifficultyMeter, StarRating, StatTile, PreviewIndicator, ProgressBar,
  SectionLabel, SectionDivider, SongDetailCard, JumpFlash, highlight, highlightRanges,
  type SongArtProps, type SongTileProps, type SongRowProps, type TagProps, type DifficultyMeterProps,
  type StarRatingProps, type StatTileProps, type PreviewIndicatorProps, type ProgressBarProps,
  type SectionLabelProps, type SectionDividerProps, type SongDetailCardProps, type JumpFlashProps,
} from './components/songs';
// People & mics
export {
  Avatar, MicTag, MicCard, PlayerChip, MicLevel, PartyStatus, MicStrip, MicSlot,
  type AvatarProps, type MicTagProps, type MicCardProps, type PlayerChipProps, type MicLevelProps, type PartyStatusProps,
  type MicStripItem, type MicStripProps, type MicSlotProps,
} from './components/people';
// Controls
export {
  Segmented, Toggle, Slider, Picker, SettingRow, SearchField, KeyButton, Stepper, SkipPrompt,
  MicColorPicker, stepMicColor, InputGrid, moveInputGrid, SoundRow,
  type SegmentedProps, type ToggleProps, type SliderProps, type PickerProps, type SettingRowProps,
  type SearchFieldProps, type KeyButtonProps, type StepperProps, type SkipPromptProps,
  type MicColorPickerProps, type InputGridProps, type SoundRowProps,
} from './components/controls';
export {
  OnScreenKeyboard,
  type OnScreenKeyboardProps, type OnScreenKeyboardHandle, type KeyboardLayer, type KeyItem,
} from './components/OnScreenKeyboard';
// In song
export {
  ScoreCard, RatingPop, PitchLane, LyricLine,
  type ScoreCardProps, type RatingPopProps, type PitchNote, type PitchBubble, type PitchLaneProps, type LyricLineProps,
} from './components/in-song';
// Surfaces
export {
  Panel, Menu, EmptyState, Notice, Overlay, Toast, ScreenColor,
  ConfirmDialog, ConfirmDialogCard, SingerPicker, capitalizeAsTyped, DIFF_OPTIONS,
  type PanelProps, type MenuItem, type MenuProps, type EmptyStateProps, type NoticeProps,
  type OverlayProps, type ToastProps, type ScreenColorProps,
  type ConfirmDialogProps, type ConfirmDialogCardProps,
  type SingerPickerProps, type SingerPickerDifficulty,
} from './components/surfaces';
// Layout (app-side, not in the reference bundle)
export { Stage, Screen, type StageProps, type ScreenProps } from './components/layout';

// Focus management
export {
  FocusProvider,
  FocusRegion,
  useFocusable,
  useFocusManager,
  useFocusRegion,
  type FocusItem,
  type FocusRegionConfig,
  type FocusRegionType,
  type UseFocusableOptions,
  type UseFocusableReturn,
  type RegionContextValue,
} from '../focus';

