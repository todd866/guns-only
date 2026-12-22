// Runs on the browser's audio thread, and does nothing there but ask the synthesiser for samples.
// The program is guns-worklet; its memory is its own, so what the page sends is copied in as it comes: what there
// is to hear, for every picture, and the recordings, one clip at a time.
class Jet extends AudioWorkletProcessor {
  #run;
  #voice;
  #samples;
  #heard;

  constructor({ processorOptions: { program } }) {
    super();
    // Compiled here: not every browser can hand a compiled program to this thread.
    const run = this.#run = new WebAssembly.Instance(new WebAssembly.Module(program), {}).exports;
    this.#voice = run.guns_sound_new(sampleRate);
    this.#look();
    this.port.onmessage = ({ data }) => {
      if (data.length === this.#heard.length) {
        this.#heard.set(data);
      } else if (data.samples) {
        const { clip, rate, samples } = data;
        const at = run.guns_sound_room(this.#voice, samples.length);
        new Int16Array(run.memory.buffer, at, samples.length).set(samples);
        run.guns_sound_clip(this.#voice, clip, rate);
        this.#look();
      }
    };
  }

  /** Where the program keeps things. It moves only when a clip makes the memory grow. */
  #look() {
    const run = this.#run;
    this.#samples = new Float32Array(run.memory.buffer, run.guns_sound_left(this.#voice), 2048);
    this.#heard = new Float32Array(run.memory.buffer, run.guns_sound_heard(this.#voice), run.guns_sound_size());
  }

  process(_, [[left, right]]) {
    const gap = this.#run.guns_sound_render(this.#voice, left.length);
    left.set(this.#samples.subarray(0, left.length));
    right?.set(this.#samples.subarray(gap, gap + left.length));
    return true;
  }
}
registerProcessor("jet", Jet);
