import { useEffect } from "react";
import { audioPlayer } from "@/core/services";
import type { AudioAnalysis } from "@/lib/audio-player";
import { chatApplication } from "@/lib/chat/application";
import { chatEventMatchesView } from "@/lib/chat/projection";
import { createEventSubscriptions } from "@/lib/event-subscriptions";
import { events, type IdleBehavior } from "@/lib/generated/ipc";
import { onChatCue } from "@/lib/kokoro-bridge";
import { harnessStateCue } from "@/features/harness/harness-state";

export interface AvatarPerformer {
  playCue(cue: string): void;
  playIdleBehavior(behavior: IdleBehavior): void;
  updateSpeech(analysis: AudioAnalysis): void;
}

/** Bind inputs for the lifetime of the mounted renderer in either window. */
export function useAvatarPerformance(current: () => AvatarPerformer | null, visemes = false, enabled = true) {
  useEffect(() => {
    if (!enabled) return;
    const subscriptions = createEventSubscriptions();
    subscriptions.listen(onChatCue, data => {
      if (chatEventMatchesView(chatApplication.getSnapshot(), data)) {
        current()?.playCue(data.cue);
      }
    });
    subscriptions.listen(events.idleBehavior.listen, ({ payload }) => {
      if (payload?.character_id && payload.character_id !== chatApplication.getSnapshot().character_id) return;
      if (payload?.behavior) current()?.playIdleBehavior(payload.behavior);
    });
    let lastHarnessCue = "";
    subscriptions.listen(events.harnessStateUpdated.listen, ({ payload }) => {
      const cue = harnessStateCue(payload.state);
      if (!cue || cue === lastHarnessCue) return;
      lastHarnessCue = cue;
      current()?.playCue(cue);
    });
    const onSpeech = (analysis: AudioAnalysis) => current()?.updateSpeech(analysis);
    audioPlayer.addAmplitudeListener(onSpeech);
        const releaseVisemes = visemes ? audioPlayer.useSpeechVisemes?.() : undefined;

    return () => {
      subscriptions.dispose();
            releaseVisemes?.();
      audioPlayer.removeAmplitudeListener(onSpeech);
    };
    }, [current, visemes, enabled]);
}
