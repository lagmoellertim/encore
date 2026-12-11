import { useCallback, useEffect, useMemo, useState } from 'react';
import { useSettings } from '../../hooks/useSettings';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import { eventActive, eventDelete, eventDetail, eventEnd, eventList, eventStart } from '../../services/api';
import { useShell } from '../../shell/ShellContext';
import type { EventDetail, EventRecord } from '../../ipc/bindings';
import { EventSummaryView, EventsHubView } from './EventsView';

/** The event ended a moment ago from the hub: its summary opens with the celebration. */
let justEnded: string | null = null;

const nowSec = () => Math.floor(Date.now() / 1000);

/**
 * The Events container: without `eventId` the hub (start, the running event, the past ones), with it that event's
 * summary. Loads from the store and refreshes the clock each half minute, so a running event's times move on.
 */
export function EventsScreen({ eventId }: { eventId?: string }) {
  const { openTab, back, addToast } = useShell();
  const { settings } = useSettings();
  const still = !!settings.reduce_motion;
  const [now, setNow] = useState(nowSec);
  useEffect(() => {
    const t = window.setInterval(() => setNow(nowSec()), 30_000);
    return () => window.clearInterval(t);
  }, []);

  const fail = useCallback(
    (what: string) => (err: unknown) => {
      console.warn(`[Events] ${what}:`, err);
      addToast(`${what}.`, { type: 'error' });
    },
    [addToast]
  );

  // The hub's data.
  const [active, setActive] = useState<EventRecord | null>(null);
  const [activeDetail, setActiveDetail] = useState<EventDetail | null>(null);
  const [past, setPast] = useState<EventRecord[]>([]);
  const [loaded, setLoaded] = useState(false);
  const loadHub = useCallback(() => {
    Promise.all([eventActive(), eventList()])
      .then(([a, list]) => {
        setActive(a);
        setPast(list);
        setLoaded(true);
        if (a) eventDetail(a.id).then(setActiveDetail, () => setActiveDetail(null));
        else setActiveDetail(null);
      })
      .catch(fail('Could not load the events'));
  }, [fail]);

  // A summary's data.
  const [detail, setDetail] = useState<EventDetail | null>(null);
  const [celebrate, setCelebrate] = useState(() => !!eventId && justEnded === eventId);
  const loadDetail = useCallback(() => {
    if (!eventId) return;
    eventDetail(eventId).then(setDetail).catch(fail('Could not load the event'));
  }, [eventId, fail]);

  useEffect(() => {
    if (eventId) {
      if (justEnded === eventId) justEnded = null;
      loadDetail();
    } else loadHub();
  }, [eventId, loadDetail, loadHub]);

  const covers = useMemo(() => {
    const out: Record<string, string | null> = {};
    for (const r of detail?.rounds ?? []) out[r.id] = r.cover_path ? (getMediaUrlSync(r.cover_path) ?? null) : null;
    return out;
  }, [detail]);

  if (eventId) {
    if (!detail) return <div className="enc" data-screen="events" />;
    return (
      <div data-screen="events" data-event-id={eventId} style={{ display: 'contents' }}>
        <EventSummaryView
          detail={detail}
          covers={covers}
          nowSec={now}
          still={still}
          celebrate={celebrate}
          onEnd={() => {
            eventEnd(eventId)
              .then(() => {
                setCelebrate(true);
                setNow(nowSec());
                loadDetail();
              })
              .catch(fail('Could not end the event'));
          }}
          onDelete={() => {
            eventDelete(eventId)
              .then(() => openTab('events'))
              .catch(fail('Could not delete the event'));
          }}
          onBack={back}
        />
      </div>
    );
  }

  if (!loaded) return <div className="enc" data-screen="events" />;
  return (
    <div data-screen="events" style={{ display: 'contents' }}>
      <EventsHubView
        active={active}
        activeDetail={activeDetail}
        past={past}
        nowSec={now}
        still={still}
        onStart={(name) => {
          eventStart(name)
            .then(() => {
              setNow(nowSec());
              loadHub();
              addToast(`${name} is running: songs sung with a name count for it.`, { type: 'success' });
            })
            .catch(fail('Could not start the event'));
        }}
        onOpen={(id) => openTab('events', { eventId: id })}
        onEnd={(id) => {
          eventEnd(id)
            .then(() => {
              justEnded = id;
              openTab('events', { eventId: id });
            })
            .catch(fail('Could not end the event'));
        }}
        onDelete={(id) => {
          eventDelete(id).then(loadHub).catch(fail('Could not delete the event'));
        }}
        onBack={back}
      />
    </div>
  );
}
