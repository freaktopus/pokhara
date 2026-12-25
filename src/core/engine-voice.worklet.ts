// The engine voice's audio thread: `rpm` and `load` come in as parameters, so the page may stutter and the engine doesn't.
import { random } from './audio';
import { EngineVoice, type Take } from './engine-voice';

// The audio thread's own globals, which TypeScript's DOM library leaves out.
declare const sampleRate: number;
declare class AudioWorkletProcessor {}
declare function registerProcessor(name: string, processor: new (options: AudioWorkletNodeOptions) => AudioWorkletProcessor): void;

registerProcessor('engine-voice', class extends AudioWorkletProcessor {
  static parameterDescriptors = [
    { name: 'rpm', defaultValue: 0, automationRate: 'k-rate' },
    { name: 'load', defaultValue: 0, automationRate: 'k-rate' },
  ];
  private readonly voice: EngineVoice;

  constructor(options: AudioWorkletNodeOptions) {
    super();
    const { recording, take, seed } = options.processorOptions as { recording: Float32Array; take: Take; seed: number };
    this.voice = new EngineVoice(recording, sampleRate, take, random(seed));
  }

  process(_: Float32Array[][], [[out]]: Float32Array[][], { rpm, load }: Record<string, Float32Array>): boolean {
    this.voice.process(out, rpm[0], load[0]);
    return true;
  }
});
