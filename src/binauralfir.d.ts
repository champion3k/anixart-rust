  declare module "binauralfir" {
  export default class BinauralFIR {
    constructor(options: { audioContext: AudioContext });
    readonly input: AudioNode;
    HRTFDataset: {
      azimuth: number;
      elevation: number;
      distance: number;
      buffer: AudioBuffer;
    }[];
    setPosition(azimuth: number, elevation: number, distance: number): void;
    connect(destination: AudioNode): void;
    disconnect(destination: AudioNode): void;
  }
}
