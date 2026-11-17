import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { FullSettings, SettingsPatch, StemsMode, StemsRunOn, StemsSpeed } from '../../hooks/useSettings';
import type { StemsOverview } from '../../ipc';
import {
  stemsOverview,
  stemsDownloadModel,
  stemsCancelModel,
  stemsRemoveModel,
  stemsUseModel,
  stemsTestSpeed,
  stemsResplit,
  stemsRemoveGenerated,
  listenStemsChanged,
} from '../../services/api';
import type {
  SettingsVocalSplittingProps,
} from './SettingsView';
import type {
  SplitMode,
  SplitRunOn,
  SplitSpeed,
  VocalSplittingHardware,
  VocalSplittingLibrary,
  VocalSplittingGenerated,
  VocalSplittingModel,
  VocalSplittingSettings,
} from './VocalSplittingView';

function toViewModel(m: import('../../ipc').VocalSplittingModel): VocalSplittingModel {
  return {
    ...m,
    quality: m.quality ?? undefined,
    sdr: m.sdr ?? undefined,
    karaoke: m.karaoke ?? undefined,
    speed: m.speed ?? undefined,
    error: m.error ?? undefined,
  };
}

function toViewGenerated(g: import('../../ipc').VocalSplittingGenerated): VocalSplittingGenerated {
  return {
    songs: g.songs,
    mb: g.mb,
    by: g.by ?? undefined,
  };
}

export function toStemsMode(mode: SplitMode): StemsMode {
  switch (mode) {
    case 'Off':
      return 'off';
    case 'Picked and new songs':
      return 'picked_and_new';
    case 'All songs':
      return 'all';
  }
}

export function toSplitMode(mode: StemsMode): SplitMode {
  switch (mode) {
    case 'off':
      return 'Off';
    case 'picked_and_new':
      return 'Picked and new songs';
    case 'all':
      return 'All songs';
  }
}

export function toStemsRunOn(runOn: SplitRunOn): StemsRunOn {
  switch (runOn) {
    case 'Best':
      return 'best';
    case 'Processor':
      return 'processor';
    case 'Graphics card':
      return 'graphics_card';
    case 'AI accelerator':
      return 'ai_accelerator';
  }
}

export function toSplitRunOn(runOn: StemsRunOn): SplitRunOn {
  switch (runOn) {
    case 'best':
      return 'Best';
    case 'processor':
      return 'Processor';
    case 'graphics_card':
      return 'Graphics card';
    case 'ai_accelerator':
      return 'AI accelerator';
  }
}

export function toStemsSpeed(speed: SplitSpeed): StemsSpeed {
  switch (speed) {
    case 'Slow':
      return 'slow';
    case 'Balanced':
      return 'balanced';
    case 'Fast':
      return 'fast';
  }
}

export function toSplitSpeed(speed: StemsSpeed): SplitSpeed {
  switch (speed) {
    case 'slow':
      return 'Slow';
    case 'balanced':
      return 'Balanced';
    case 'fast':
      return 'Fast';
  }
}

const DEFAULT_HARDWARE: VocalSplittingHardware = {
  battery: false,
  options: ['Best', 'Processor'],
  notWithModel: [],
};

const DEFAULT_LIBRARY: VocalSplittingLibrary = {
  ready: 0,
  total: 0,
};

const DEFAULT_GENERATED: VocalSplittingGenerated = {
  songs: 0,
  mb: 0,
};

export interface UseVocalSplittingOptions {
  settings: FullSettings;
  onChange: (patch: Partial<SettingsPatch>) => Promise<void>;
  onNotify?: (message: string, type?: 'warning') => void;
}

/**
 * Loads stems_overview, follows stems_changed, coordinates model downloads and speed tests,
 * and maps actions to Tauri commands and settings saves (doc-37).
 */
export function useVocalSplitting({
  settings,
  onChange,
  onNotify,
}: UseVocalSplittingOptions): SettingsVocalSplittingProps {
  const [overview, setOverview] = useState<StemsOverview | null>(null);
  const pendingTestModelRef = useRef<string | null>(null);

  // Load initial overview and subscribe to stems_changed
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    let gone = false;

    stemsOverview()
      .then((ov) => {
        if (!gone) setOverview(ov);
      })
      .catch(console.warn);

    listenStemsChanged((ov) => {
      if (!gone) setOverview(ov);
    })
      .then((fn) => {
        if (gone) fn();
        else unlisten = fn;
      })
      .catch(console.warn);

    return () => {
      gone = true;
      unlisten?.();
    };
  }, []);

  // Expose test inspection hook
  useEffect(() => {
    (window as any).__setStemsOverview = (ov: StemsOverview) => {
      setOverview(ov);
    };
  }, []);

  // Coordinate download -> speed test sequence (doc-37 decision 4)
  useEffect(() => {
    const pendingId = pendingTestModelRef.current;
    if (!pendingId || !overview) return;

    // Check if currently downloading this model
    const isDownloading = overview.busy?.id === pendingId && overview.busy.step === 'download';
    if (isDownloading) return;

    const model = overview.models.find((m) => m.id === pendingId);
    if (model?.downloaded) {
      pendingTestModelRef.current = null;
      stemsTestSpeed(pendingId).catch((err) => {
        console.warn('Failed to start speed test after download:', err);
      });
    } else if (model?.error || !overview.busy) {
      // Failed or cancelled
      pendingTestModelRef.current = null;
    }
  }, [overview]);

  // Merge overview settings with useSettings to keep latest store/patch values synced
  const effectiveSettings: VocalSplittingSettings = useMemo(() => {
    if (!overview) {
      return {
        model: settings.stems_model,
        mode: toSplitMode(settings.stems_mode),
        live: settings.stems_live,
        pauseOnBattery: settings.stems_pause_on_battery,
        runOn: toSplitRunOn(settings.stems_run_on),
        speed: toSplitSpeed(settings.stems_speed),
      };
    }
    return {
      ...overview.settings,
      model: settings.stems_model !== undefined ? settings.stems_model : overview.settings.model,
      mode: settings.stems_mode ? toSplitMode(settings.stems_mode) : overview.settings.mode,
      live: settings.stems_live !== undefined ? settings.stems_live : overview.settings.live,
      pauseOnBattery:
        settings.stems_pause_on_battery !== undefined
          ? settings.stems_pause_on_battery
          : overview.settings.pauseOnBattery,
      runOn: settings.stems_run_on ? toSplitRunOn(settings.stems_run_on) : overview.settings.runOn,
      speed: settings.stems_speed ? toSplitSpeed(settings.stems_speed) : overview.settings.speed,
    };
  }, [overview, settings]);

  const onChooseModel = useCallback(
    async (id: string) => {
      pendingTestModelRef.current = id;
      try {
        await stemsDownloadModel(id);
      } catch (err) {
        pendingTestModelRef.current = null;
        console.warn('Failed to download model:', err);
        onNotify?.("Couldn't start downloading the model.", 'warning');
      }
    },
    [onNotify]
  );

  const onCancelModel = useCallback(async (id: string) => {
    if (pendingTestModelRef.current === id) {
      pendingTestModelRef.current = null;
    }
    try {
      await stemsCancelModel(id);
    } catch (err) {
      console.warn('Failed to cancel model operation:', err);
    }
  }, []);

  const onRemoveModel = useCallback(
    async (id: string) => {
      try {
        await stemsRemoveModel(id);
        if (settings.stems_model === id) {
          await onChange({ stems_model: null });
        }
      } catch (err) {
        console.warn('Failed to remove model:', err);
        onNotify?.("Couldn't remove that model.", 'warning');
      }
    },
    [settings.stems_model, onChange, onNotify]
  );

  const onUseModel = useCallback(
    async (id: string) => {
      try {
        await stemsUseModel(id);
        await onChange({ stems_model: id });
      } catch (err) {
        console.warn('Failed to use model:', err);
        onNotify?.("Couldn't use that model.", 'warning');
      }
    },
    [onChange, onNotify]
  );

  const onTestModel = useCallback(
    async (id: string) => {
      try {
        await stemsTestSpeed(id);
      } catch (err) {
        console.warn('Failed to run speed test:', err);
        onNotify?.("Couldn't run the speed test.", 'warning');
      }
    },
    [onNotify]
  );

  const onChangeMode = useCallback(
    async (mode: SplitMode) => {
      await onChange({ stems_mode: toStemsMode(mode) });
    },
    [onChange]
  );

  const onChangeLive = useCallback(
    async (live: boolean) => {
      await onChange({ stems_live: live });
    },
    [onChange]
  );

  const onChangePauseOnBattery = useCallback(
    async (pause: boolean) => {
      await onChange({ stems_pause_on_battery: pause });
    },
    [onChange]
  );

  const onChangeRunOn = useCallback(
    async (runOn: SplitRunOn) => {
      await onChange({ stems_run_on: toStemsRunOn(runOn) });
    },
    [onChange]
  );

  const onChangeSpeed = useCallback(
    async (speed: SplitSpeed) => {
      await onChange({ stems_speed: toStemsSpeed(speed) });
    },
    [onChange]
  );

  const onSplitAgain = useCallback(async (_modelId: string) => {
    try {
      await stemsResplit();
    } catch (err) {
      console.warn('Failed to resplit songs:', err);
    }
  }, []);

  const onRemoveGuideVocals = useCallback(async () => {
    try {
      await stemsRemoveGenerated();
      if (settings.stems_mode === 'all') {
        await onChange({ stems_mode: 'picked_and_new' });
      }
    } catch (err) {
      console.warn('Failed to remove guide vocals:', err);
      onNotify?.("Couldn't remove guide vocals.", 'warning');
    }
  }, [settings.stems_mode, onChange, onNotify]);

  return {
    models: overview?.models ? overview.models.map(toViewModel) : [],
    settings: effectiveSettings,
    hardware: overview?.hardware ?? DEFAULT_HARDWARE,
    now: overview?.now ?? null,
    waiting: overview?.waiting ?? 0,
    library: overview?.library ?? DEFAULT_LIBRARY,
    paused: overview?.paused ?? null,
    generated: overview?.generated ? toViewGenerated(overview.generated) : DEFAULT_GENERATED,
    busy: overview?.busy ?? null,
    testResult: overview?.testResult ?? null,
    onChooseModel,
    onCancelModel,
    onRemoveModel,
    onUseModel,
    onTestModel,
    onChangeMode,
    onChangeLive,
    onChangePauseOnBattery,
    onChangeRunOn,
    onChangeSpeed,
    onSplitAgain,
    onRemoveGuideVocals,
  };
}
