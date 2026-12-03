<script lang="ts">
  let {
    images,
    interval = 4500,
    fade = 1100,
    sync = false,
  }: { images: string[]; interval?: number; fade?: number; sync?: boolean } = $props();

  const list = $derived(images.filter(Boolean));
  let idx = $state(0);

  $effect(() => {
    if (list.length < 2) return;
    idx = Math.floor(Math.random() * list.length);
    let iv: ReturnType<typeof setInterval> | undefined;
    const start = () => {
      iv = setInterval(() => {
        idx = (idx + 1) % list.length;
      }, interval);
    };
    // рассинхрон: каждый слайд начинает цикл в свой случайный момент
    const delay = sync ? 0 : Math.random() * interval;
    const t = setTimeout(start, delay);
    return () => {
      clearTimeout(t);
      if (iv) clearInterval(iv);
    };
  });
</script>

<div class="ss" style="--fade: {fade}ms">
  {#each list as src, i (src)}
    <div
      class="layer"
      class:on={i === idx}
      style="background-image:url('{src}'); --d: {i * -4.5}s"
    ></div>
  {/each}
</div>

<style>
  .ss {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  .layer {
    position: absolute;
    inset: -4%;
    background: center 22% / cover no-repeat;
    opacity: 0;
    transition: opacity var(--fade) ease;
    animation: pan 24s ease-in-out infinite alternate;
  }
  .layer.on {
    opacity: 1;
  }
  @keyframes pan {
    from {
      transform: scale(1.05) translateX(0.5%);
    }
    to {
      transform: scale(1.16) translateX(-1.5%);
    }
  }
</style>
