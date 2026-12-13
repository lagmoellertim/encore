/*
 * Encore, the design system (2026-11-14): its tokens and base styles (encore.css), the bundled faces (Bricolage
 * Grotesque for display, Inter for text), the shared components, the mic colours and the frame slots a screen draws
 * into when it shares the song stage.
 */
import '@fontsource-variable/inter';
import '@fontsource-variable/bricolage-grotesque/opsz.css';
import './encore.css';
import './kit.css';

export * from './components';
export * from './mics';
export * from './slots';
export * from './kit';
export * from './icons';
export * from './logic';
export * from './names';
export * from './plugins';
export * from './stems';
export * from './store';
export * from './arriving';
export * from './song';
export * from './stage';
export * from './valueEdit';
export * from './colorGrid';
export { useInputDevice } from '../../input';
export type { MicColor, MicNumber } from '../lib';
export * from './emoji';
export * from './emojiPicker';
