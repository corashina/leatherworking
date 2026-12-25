// The browser needs some time to make each shader program. The usual call makes them one after the
// other, and the browser draws nothing else until they are ready. The first loading screen needs all
// of them, so here the browser makes them at the same time, and the loading screen continues to move.
// Until they are ready, a program is an empty object that takes its place, and no triangle is drawn.

const programs = new WeakMap();
const emptyPass = new Proxy({}, { get: () => () => {} });
let isFirst = false;
let left = 0;
let queue;
let isDrawn = false;

export function start_together() {
  isFirst = true;
  const { createRenderPipeline } = GPUDevice.prototype;
  GPUDevice.prototype.createRenderPipeline = function (plan) {
    if (!isFirst) return createRenderPipeline.call(this, plan);
    queue = this.queue;
    const place = {};
    left += 1;
    this.createRenderPipelineAsync(plan)
      // The usual call shows the error in the same way as the rest of the game.
      .catch(() => createRenderPipeline.call(this, plan))
      .then((program) => {
        programs.set(place, program);
        left -= 1;
      });
    return place;
  };
  const { setPipeline } = GPURenderPassEncoder.prototype;
  GPURenderPassEncoder.prototype.setPipeline = function (program) {
    setPipeline.call(this, programs.get(program) ?? program);
  };
  const { beginRenderPass } = GPUCommandEncoder.prototype;
  GPUCommandEncoder.prototype.beginRenderPass = function (plan) {
    return isFirst ? emptyPass : beginRenderPass.call(this, plan);
  };
}

/// The number of programs that are not ready.
export function programs_left() {
  return left;
}

/// From now on, the game draws, and it makes each new program with the usual call.
export function start_drawing() {
  isFirst = false;
}

/// Asks the graphics card for the end of its work until now. `is_drawn` is true after it.
export function watch_drawing() {
  if (!queue) isDrawn = true;
  queue?.onSubmittedWorkDone().then(() => (isDrawn = true));
}

export function is_drawn() {
  return isDrawn;
}
