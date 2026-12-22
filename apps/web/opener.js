// Opens a pack of recordings away from the threads that draw and play. Answers with one message for each clip.
onmessage = async ({ data: { program, pack } }) => {
  const { instance: { exports: run } } = await WebAssembly.instantiate(program, {});
  const opening = run.guns_pack_new(pack.length);
  new Uint8Array(run.memory.buffer, run.guns_pack_bytes(opening), pack.length).set(pack);
  for (let clip; (clip = run.guns_pack_next(opening)) !== -1;) {
    if (clip < 0) throw new Error("the sound pack is damaged");
    const at = run.guns_pack_samples(opening);
    const samples = new Int16Array(run.memory.buffer, at, run.guns_pack_count(opening)).slice();
    postMessage({ clip, rate: run.guns_pack_rate(opening), samples }, [samples.buffer]);
  }
  postMessage(null);
};
