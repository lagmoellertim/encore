#!/usr/bin/env node
import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { z } from 'zod';
import * as tools from './tools.ts';

// Version and Node check
const [major] = process.versions.node.split('.').map(Number);
if (major < 23) {
  console.error(`Dev harness requires Node >= 23 for native TypeScript support (current: ${process.version})`);
  process.exit(1);
}

const server = new McpServer({
  name: 'aurakaraoke-dev-harness',
  version: '0.1.0',
});

// 1. app_start
server.tool(
  'app_start',
  'Build and launch AuraKaraoke native app under test harness',
  {
    headless: z.boolean().optional().describe('Run invisible without stealing focus (default: true)'),
    muted: z.boolean().optional().describe('Mute master audio output (default: true)'),
    library_dir: z.string().optional().describe('Song library folder to scan (default: target/test-songs)'),
    data_dir: z.string().optional().describe('App data directory for SQLite db and settings (default: fresh temp dir)'),
    fake_mics: z.array(z.string()).optional().describe('Optional list of WAV file paths for synthetic mic inputs'),
    rebuild: z.boolean().optional().describe('Check and build stale frontend/backend (default: true)'),
  },
  async (args) => {
    try {
      const res = await tools.appStart(args);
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
  'Restart AuraKaraoke app with updated code or options',
  {
    headless: z.boolean().optional(),
    muted: z.boolean().optional(),
    library_dir: z.string().optional(),
    data_dir: z.string().optional(),
    fake_mics: z.array(z.string()).optional(),
    rebuild: z.boolean().optional(),
  },
  async (args) => {
    try {
      const res = await tools.appRestart(args);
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
  'Stop running AuraKaraoke app process',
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
  'Check running status, uptime, PID, and crash diagnostics',
  {},
  async () => {
    const res = tools.appStatus();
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
  'Capture Retina screenshot of the live webview window',
  {
    save_to: z.string().optional().describe('Optional destination PNG file path'),
  },
  async (args) => {
    try {
      const res = await tools.screenshot(args.save_to);
      return {
        content: [{ type: 'text', text: JSON.stringify(res, null, 2) }],
      };
    } catch (err: any) {
      return {
        content: [{ type: 'text', text: `Failed to capture screenshot: ${err.message}` }],
        isError: true,
      };
    }
  }
);

// 7. press
server.tool(
  'press',
  'Dispatch keyboard navigation keys to active window',
  {
    keys: z.array(z.string()).describe('List of key names, e.g. ["ArrowDown", "Enter"]'),
    repeat: z.number().optional().describe('Number of times to repeat sequence (default: 1)'),
    delay_ms: z.number().optional().describe('Delay between repeats in ms (default: 50)'),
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

async function main() {
  const transport = new StdioServerTransport();
  await server.connect(transport);
  console.error('[Harness] Dev harness MCP server running on stdio');
}

main().catch((err) => {
  console.error('[Harness] Fatal error:', err);
  process.exit(1);
});
