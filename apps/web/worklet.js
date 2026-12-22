// Runs on the browser's audio thread, and does nothing there but ask the synthesiser for samples.
// The program is guns-worklet; its memory is its own, so the page's bytes are copied in as they come.
class Jet extends AudioWorkletProcessor {
  #run;
  #voice;
  #samples;

  constructor({ processorOptions: { program } }) {
    super();
    // Compiled here: not every browser can hand a compiled program to this thread.
    const run = this.#run = new WebAssembly.Instance(new WebAssembly.Module(program), {}).exports;
    this.#voice = run.guns_sound_new(sampleRate);
    // It asks for no memory after this, so these stay where they are.
    this.#samples = new Float32Array(run.memory.buffer, run.guns_sound_left(this.#voice));
    const heard = new Float32Array(run.memory.buffer, run.guns_sound_heard(this.#voice), run.guns_sound_size());
    this.port.onmessage = ({ data }) => { if (data.length === heard.length) heard.set(data); };
  }

  process(_, [[left, right]]) {
    const gap = this.#run.guns_sound_render(this.#voice, left.length);
    left.set(this.#samples.subarray(0, left.length));
    right?.set(this.#samples.subarray(gap, gap + left.length));
    return true;
  }
}
registerProcessor("jet", Jet);
