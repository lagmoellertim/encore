#!/usr/bin/env node
import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { z } from 'zod';
import * as tools from './tools.ts';
import { captureEvidence, repoRoot, withLibrarySize } from './commands.ts';

// Version and Node check
const [major] = process.versions.node.split('.').map(Number);
if (major < 23) {
  console.error(`Dev harness requires Node >= 23 for native TypeScript support (current: ${process.version})`);
  process.exit(1);
}

// Agents may start this server from anywhere; paths such as target/ are relative to its own checkout.
process.chdir(repoRoot);

const server = new McpServer({
  name: 'encore-dev-harness',
  version: '0.1.0',
});

// 1. app_start
server.tool(
  'app_start',
  'Build and launch Encore native app under test harness',
  {
    headless: z.boolean().optional().describe('Run invisible without stealing focus (default: true)'),
    muted: z.boolean().optional().describe('Mute master audio output (default: true)'),
    library_dir: z.string().optional().describe('Song library folder to scan (default: target/test-songs, 4 songs). Test songs are written only to folders inside target/; any other folder is scanned as it is'),
    library_size: z.number().optional().describe('Generate and use a library of this many songs with varied covers, e.g. 200'),
    data_dir: z.string().optional().describe('App data directory for SQLite db and settings (default: fresh temp dir)'),
    fake_mics: z.array(z.string()).optional().describe('Optional list of WAV file paths for synthetic mic inputs'),
    room: z.object({ coupling_db: z.number().optional(), delay_ms: z.number().optional(), tail_ms: z.number().optional(), drift_ppm: z.number().optional(), ir: z.string().optional() }).optional().describe('Simulated room heard by fake mics: song through an impulse response (ir: WAV path, default a synthetic decaying room), coupling in dB (-100 or below: no room), delay in ms, tail in ms, drift in ppm'),
    fake_plugins: z.boolean().optional().describe('Enable built-in echo reference plugin in debug builds (ENCORE_FAKE_PLUGINS=1)'),
    fake_sources: z.boolean().optional().describe('Enable fake source plugin in debug builds (ENCORE_FAKE_SOURCES=1)'),
    rebuild: z.boolean().optional().describe('Check and build stale frontend/backend (default: true)'),
  },
  async (args) => {
    try {
      const res = await tools.appStart(withLibrarySize(args));
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to start app: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 2. app_restart
server.tool(
  'app_restart',
  'Restart Encore app with updated code or options',
  {
    headless: z.boolean().optional(),
    muted: z.boolean().optional(),
    library_dir: z.string().optional(),
    library_size: z.number().optional(),
    data_dir: z.string().optional(),
    fake_mics: z.array(z.string()).optional(),
    room: z.object({ coupling_db: z.number().optional(), delay_ms: z.number().optional(), tail_ms: z.number().optional(), drift_ppm: z.number().optional(), ir: z.string().optional() }).optional().describe('Simulated room heard by fake mics: song through an impulse response (ir: WAV path, default a synthetic decaying room), coupling in dB (-100 or below: no room), delay in ms, tail in ms, drift in ppm'),
    fake_plugins: z.boolean().optional(),
    fake_sources: z.boolean().optional(),
    rebuild: z.boolean().optional(),
  },
  async (args) => {
    try {
      const res = await tools.appRestart(withLibrarySize(args));
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to restart app: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 3. app_stop
server.tool(
  'app_stop',
  'Stop running Encore app process',
  {},
  async () => {
    try {
      const res = await tools.appStop();
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to stop app: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 4. app_status
server.tool(
  'app_status',
  'Check running status, uptime, PID, crash diagnostics, and which checkout this server acts on (repo_root)',
  {},
  async () => {
    const res = { ...tools.appStatus(), repo_root: repoRoot };
    return {
      content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
    };
  }
);

// 5. logs
server.tool(
  'logs',
  'Query unified log buffer from Rust backend, webview console, and build system',
  {
    since: z.number().optional().describe('Log cursor id from previous call'),
    level: z.enum(['trace', 'debug', 'info', 'warn', 'error']).optional(),
    source: z.enum(['rust', 'webview', 'build', 'harness']).optional(),
    grep: z.string().optional().describe('Regex/string filter for log message'),
    limit: z.number().optional().describe('Max entries to return (default: 200)'),
  },
  async (args) => {
    const res = tools.getLogs(args);
    return {
      content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
    };
  }
);

// 6. screenshot
server.tool(
  'screenshot',
  'Show the app window as an image, and save the full-size PNG as evidence for the ticket',
  {
    name: z.string().optional().describe('Short file name for the evidence, e.g. "library-mouse-1280x720"'),
    save_to: z.string().optional().describe('Save to this PNG path instead of the evidence folder'),
  },
  async (args) => {
    try {
      const { preview, ...res } = await captureEvidence(args);
      return {
        content: [
          { type: 'image', data: preview.toString('base64'), mimeType: 'image/png' },
          { type: 'text', text: JSON.stringify(res, null, 2) },
        ],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to capture screenshot: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 6b. move_mouse
server.tool(
  'move_mouse',
  'Move the mouse pointer, so the app switches to mouse mode. Triggers no hover handlers and no CSS :hover; use hover for handlers',
  {
    selector: z.string().optional().describe('CSS selector to move to the center of'),
    x: z.number().optional().describe('Window X coordinate'),
    y: z.number().optional().describe('Window Y coordinate'),
  },
  async (args) => {
    try {
      return { content: [{ type: 'text', text: JSON.stringify(await tools.moveMouse(args), null, 2) }] };
    } catch (err: any) {
      return { content: [{ type: 'text', text: `Failed to move mouse: ${err.message}` }], isError: true };
    }
  }
);

// 6b2. hover
server.tool(
  'hover',
  'Move the mouse onto what is at a point and trigger its hover handlers (onMouseEnter, onMouseLeave). CSS :hover stays off, because no tool can produce it under WebDriver',
  {
    selector: z.string().optional().describe('CSS selector to hover the center of'),
    x: z.number().optional().describe('Window X coordinate'),
    y: z.number().optional().describe('Window Y coordinate'),
  },
  async (args) => {
    try {
      return { content: [{ type: 'text', text: JSON.stringify(await tools.hover(args), null, 2) }] };
    } catch (err: any) {
      return { content: [{ type: 'text', text: `Failed to hover: ${err.message}` }], isError: true };
    }
  }
);

// 6b3. settle
server.tool(
  'settle',
  'Wait for the app to react, then end running transitions. A hidden window never finishes them, so call this before measuring positions or sizes',
  {
    wait_ms: z.number().optional().describe('Time to wait first in ms (default 300)'),
  },
  async (args) => {
    try {
      return { content: [{ type: 'text', text: JSON.stringify(await tools.settle(args.wait_ms), null, 2) }] };
    } catch (err: any) {
      return { content: [{ type: 'text', text: `Failed to settle: ${err.message}` }], isError: true };
    }
  }
);

// 6c. wheel
server.tool(
  'wheel',
  'Turn the mouse wheel over an element or point',
  {
    delta_y: z.number().describe('Pixels to scroll; positive scrolls down'),
    selector: z.string().optional().describe('CSS selector to scroll over'),
    x: z.number().optional().describe('Window X coordinate'),
    y: z.number().optional().describe('Window Y coordinate'),
  },
  async (args) => {
    try {
      return { content: [{ type: 'text', text: JSON.stringify(await tools.wheel(args), null, 2) }] };
    } catch (err: any) {
      return { content: [{ type: 'text', text: `Failed to turn wheel: ${err.message}` }], isError: true };
    }
  }
);

// 6d. resize_window
server.tool(
  'resize_window',
  'Resize the app window, to check a screen at other sizes and shapes',
  {
    width: z.number().describe('Window width in pixels'),
    height: z.number().describe('Window height in pixels'),
  },
  async (args) => {
    try {
      return { content: [{ type: 'text', text: JSON.stringify(await tools.resizeWindow(args.width, args.height), null, 2) }] };
    } catch (err: any) {
      return { content: [{ type: 'text', text: `Failed to resize window: ${err.message}` }], isError: true };
    }
  }
);

// 7. press
server.tool(
  'press',
  'Press keys in the active window, one after another',
  {
    keys: z.array(z.string()).describe('Key names, pressed in order, e.g. ["ArrowDown", "Enter"]. "Control+f" holds keys together as a chord'),
    repeat: z.number().optional().describe('Number of times to repeat sequence (default: 1)'),
    delay_ms: z.number().optional().describe('Delay after each key in ms (default: 50)'),
  },
  async (args) => {
    try {
      const res = await tools.press(args);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to press keys: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 7b. press_pad
server.tool(
  'press_pad',
  'Send gamepad button press (debug build only). Buttons: south (A), east (B), west (X), north (Y), lb, rb, lt, rt, view, menu, up, down, left, right.',
  {
    button: z.string().describe('Gamepad button name (e.g. south, east, west, north, up, down, left, right, lb, rb, lt, rt, view, menu)'),
    hold_ms: z.number().optional().describe('Duration to hold button down in ms (default 50)'),
    repeat: z.number().optional().describe('Number of times to press (default 1)'),
    delay_ms: z.number().optional().describe('Delay between repeats in ms (default 50)'),
  },
  async (args) => {
    try {
      const res = await tools.pressPad(args);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to press gamepad button: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 8. click
server.tool(
  'click',
  'Click an element by CSS selector, visible text, or coordinates',
  {
    selector: z.string().optional().describe('CSS selector to find and click'),
    text: z.string().optional().describe('Visible text to find and click'),
    x: z.number().optional().describe('Window X coordinate'),
    y: z.number().optional().describe('Window Y coordinate'),
  },
  async (args) => {
    try {
      const res = await tools.click(args);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to click: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 9. read_screen
server.tool(
  'read_screen',
  'Inspect active screen, window title, focused element, and visible text',
  {
    include_text: z.boolean().optional().describe('Include full visible text body (default: true)'),
  },
  async (args) => {
    try {
      const res = await tools.readScreen(args.include_text ?? true);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to read screen: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 10. eval_js
server.tool(
  'eval_js',
  'Evaluate JavaScript in webview context and return result',
  {
    code: z.string().describe('JavaScript code to evaluate (supports async/await)'),
  },
  async (args) => {
    try {
      const res = await tools.evalJs(args.code);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `JS execution error: ${err.message}\n${err.stack || ''}` }],
        isError: true,
      };
    }
  }
);

// 11. app_state
server.tool(
  'app_state',
  'Get high-level app state snapshot (playback, mics, library)',
  {},
  async () => {
    try {
      const res = await tools.appState();
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to get app state: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 12. library
server.tool(
  'library',
  'Query scanned UltraStar music library',
  {
    query: z.string().optional().describe('Search filter for artist/title'),
    limit: z.number().optional().describe('Maximum songs to return'),
  },
  async (args) => {
    try {
      const res = await tools.library(args.query, args.limit);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to query library: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 13. audio_devices
server.tool(
  'audio_devices',
  'List available audio input devices detected by backend',
  {},
  async () => {
    try {
      const res = await tools.audioDevices();
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to get audio devices: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 14. inject_pitch
server.tool(
  'inject_pitch',
  'Inject synthetic pitch event for microphone',
  {
    mic: z.number().optional(),
    mic_id: z.string().optional(),
    midi: z.number(),
    clarity: z.number().optional(),
    rms: z.number().optional(),
    duration_ms: z.number().optional(),
    interval_ms: z.number().optional(),
  },
  async (args) => {
    try {
      const res = await tools.injectPitch(args);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to inject pitch: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 15. record_voice_sample
server.tool(
  'record_voice_sample',
  'Record a 5-second voice debug WAV sample',
  {
    seconds: z.number().optional().describe('Recording duration (default: 5)'),
  },
  async (args) => {
    try {
      const res = await tools.recordVoiceSample(args.seconds);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to record voice sample: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// record_output_sample
server.tool(
  'record_output_sample',
  'Record a debug WAV sample from the master audio output',
  {
    seconds: z.number().optional().describe('Recording duration (default: 5)'),
  },
  async (args) => {
    try {
      const res = await tools.recordOutputSample(args.seconds);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to record output sample: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 16. simulate_output_loss
server.tool(
  'simulate_output_loss',
  'Simulate sound output loss or restore (debug builds only)',
  {
    lost: z.boolean(),
  },
  async (args) => {
    try {
      const res = await tools.simulateOutputLoss(args.lost);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to simulate output loss: ${err.message}` }],
        isError: true,
      };
    }
  }
);

async function main() {
  const transport = new StdioServerTransport();
  await server.connect(transport);
  console.error('[Harness] Dev harness MCP server running on stdio');
}

main().catch((err) => {
  console.error('[Harness] Fatal error:', err);
  process.exit(1);
});
