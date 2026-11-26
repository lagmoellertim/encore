// Encore, the design system: tokens, faces, components and the Stage in ./encore; the input glyph tables,
// mic colour list and small helpers in ./lib; which device was used last in ./InputDevice.
export * from './encore';
export { InputDeviceProvider, useInputDevice as useInputDeviceState, useDevice } from './InputDevice';
export {
  getGlyph,
  glyphs,
  padGlyphs,
  MIC_COLORS as MIC_COLOR_KEYS,
  MIC_COLOR_ENTRIES,
  micHex,
  meterLevel,
  clamp,
  initials,
} from './lib';
export type { GlyphAction, Device, PadFamily, Rating, MicNumber } from './lib';
