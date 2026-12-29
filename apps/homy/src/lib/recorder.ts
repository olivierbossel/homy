import { useCallback, useEffect, useRef, useState } from "react";

/** What speech models listen to. */
const RATE = 16_000;
/** The server takes five minutes at most: stop a little before. */
export const MAX_SECONDS = 5 * 60 - 5;

/** The microphone needs a secure page (https, localhost or the app itself). */
export const canRecord = () =>
  typeof MediaRecorder !== "undefined" && !!navigator.mediaDevices?.getUserMedia;

/** 16-bit mono WAV. */
export function wav(samples: Float32Array, rate = RATE): Blob {
  const view = new DataView(new ArrayBuffer(44 + samples.length * 2));
  const text = (at: number, s: string) => {
    for (let i = 0; i < s.length; i++) view.setUint8(at + i, s.charCodeAt(i));
  };
  text(0, "RIFF");
  view.setUint32(4, 36 + samples.length * 2, true);
  text(8, "WAVEfmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  text(36, "data");
  view.setUint32(40, samples.length * 2, true);
  samples.forEach((s, i) => {
    view.setInt16(44 + i * 2, Math.max(-1, Math.min(1, s)) * 32767, true);
  });
  return new Blob([view.buffer], { type: "audio/wav" });
}

/** Whatever the browser recorded (WebM, MP4…), as the WAV the server reads. */
async function toWav(recorded: Blob): Promise<Blob> {
  // Decoding in a context at this rate also converts to it.
  const context = new AudioContext({ sampleRate: RATE });
  try {
    const audio = await context.decodeAudioData(await recorded.arrayBuffer());
    const mono = new Float32Array(audio.length);
    for (let c = 0; c < audio.numberOfChannels; c++)
      audio.getChannelData(c).forEach((s, i) => {
        mono[i] = (mono[i] ?? 0) + s / audio.numberOfChannels;
      });
    return wav(mono);
  } finally {
    void context.close();
  }
}

/**
 * Record the microphone. `onRecorded` gets a WAV when the member stops (or time is up); `cancel`
 * and leaving the page drop the recording. The microphone is released in every case.
 */
export function useRecorder(onRecorded: (wav: Blob) => void, onError: (e: unknown) => void) {
  const [seconds, setSeconds] = useState<number | null>(null);
  const recorder = useRef<MediaRecorder | null>(null);
  const attempt = useRef(0);
  const handlers = useRef({ onRecorded, onError });
  handlers.current = { onRecorded, onError };

  const cancel = useCallback(() => {
    attempt.current++;
    const r = recorder.current;
    recorder.current = null;
    if (r && r.state !== "inactive") r.stop();
    setSeconds(null);
  }, []);

  const stop = useCallback(() => {
    if (recorder.current?.state === "recording") recorder.current.stop();
  }, []);

  const start = useCallback(async () => {
    const mine = ++attempt.current;
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true },
      });
      const release = () => {
        for (const track of stream.getTracks()) track.stop();
      };
      // Cancelled while the browser asked for permission.
      if (mine !== attempt.current) return release();
      const r = new MediaRecorder(stream);
      const parts: Blob[] = [];
      r.ondataavailable = (e) => parts.push(e.data);
      r.onstop = async () => {
        release();
        if (mine !== attempt.current) return;
        recorder.current = null;
        setSeconds(null);
        try {
          handlers.current.onRecorded(await toWav(new Blob(parts, { type: r.mimeType })));
        } catch (e) {
          handlers.current.onError(e);
        }
      };
      r.start();
      recorder.current = r;
      setSeconds(0);
    } catch (e) {
      if (mine === attempt.current) handlers.current.onError(e);
    }
  }, []);

  const recording = seconds !== null;
  useEffect(() => {
    if (!recording) return;
    const began = Date.now();
    const timer = setInterval(() => {
      const s = Math.floor((Date.now() - began) / 1000);
      // A tick can come after the recording has ended and before this is cleared: it stays ended.
      setSeconds((now) => (now === null ? null : s));
      if (s >= MAX_SECONDS) stop();
    }, 250);
    return () => clearInterval(timer);
  }, [recording, stop]);
  useEffect(() => cancel, [cancel]);

  return { recording, seconds: seconds ?? 0, start, stop, cancel };
}
