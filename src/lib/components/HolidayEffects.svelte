<script module lang="ts">
  import {
    buildGarlandBulbs,
    buildGarlandCordPath,
    buildHangingOrnaments,
    buildPineNeedles,
    buildSkyStars,
  } from '../holiday-effects';

  const cordPath = buildGarlandCordPath(72);
  const pineNeedles = buildPineNeedles(132);
  const bulbs = buildGarlandBulbs(28).map((bulb) => ({
    ...bulb,
    socketY2: bulb.cy - 2.8,
    capX: bulb.cx - 1.6,
    capY: bulb.cy - 4.2,
    haloFill: `url(#holiday-glow-${bulb.glowId})`,
    style: `--delay: ${bulb.delaySec}s; --dur: ${bulb.durationSec}s;`,
  }));
  const ornaments = buildHangingOrnaments(9).map((orn) => {
    const glintCx = orn.x - orn.radius * 0.34;
    const glintCy = orn.dropY - orn.radius * 0.34;
    return {
      ...orn,
      style: `--sway-delay: ${orn.swayDelaySec}s; --sway-dur: ${orn.swayDurationSec}s;`,
      lineY2: orn.dropY - orn.radius,
      starPath:
        orn.kind === 'star'
          ? `M ${orn.x} ${orn.dropY - orn.radius} L ${orn.x + orn.radius * 0.24} ${orn.dropY - orn.radius * 0.24} L ${orn.x + orn.radius} ${orn.dropY} L ${orn.x + orn.radius * 0.24} ${orn.dropY + orn.radius * 0.24} L ${orn.x} ${orn.dropY + orn.radius} L ${orn.x - orn.radius * 0.24} ${orn.dropY + orn.radius * 0.24} L ${orn.x - orn.radius} ${orn.dropY} L ${orn.x - orn.radius * 0.24} ${orn.dropY - orn.radius * 0.24} Z`
          : '',
      capX: orn.x - 2.6,
      capY: orn.dropY - orn.radius - 2.2,
      fillUrl: `url(#${orn.gradientId})`,
      glintCx,
      glintCy,
      glintRx: orn.radius * 0.24,
      glintRy: orn.radius * 0.14,
      glintTransform: `rotate(-35 ${glintCx} ${glintCy})`,
    };
  });
  const stars = buildSkyStars(14).map((star) => ({
    style: `--star-left: ${star.leftPercent}%; --star-top: ${star.topPx}px; --star-size: ${star.sizePx}px; --star-delay: ${star.delaySec}s; --star-dur: ${star.durationSec}s;`,
  }));
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { Locale } from '../events';
  import {
    createFireworkBurst,
    createSnowflakes,
    createTrailGlint,
    formatHolidayBadge,
    getHolidayCopy,
    getHolidayPhase,
    isNewYearPeak,
    readHolidayPreference,
    resolveHolidayEnabled,
    resolveParticleCount,
    shouldAnimateHoliday,
    stepFireworkParticles,
    stepSnowflakes,
    stepTrailGlints,
    writeHolidayPreference,
    type HolidayPreference,
    type SnowflakeParticle,
    type SparkParticle,
    type TrailGlint,
  } from '../holiday-effects';
  import '../styles/holiday-effects.css';

  let {
    now,
    locale = 'ru',
  }: {
    now: Date;
    locale?: Locale;
  } = $props();

  let storedPreference = $state<HolidayPreference>(null);
  let reducedMotion = $state(false);
  let canvas = $state<HTMLCanvasElement | null>(null);

  let phase = $derived(getHolidayPhase(now));
  let holidayView = $derived(
    phase === 'off'
      ? null
      : {
          copy: getHolidayCopy(locale, phase),
          badgeText: formatHolidayBadge(locale, phase, now),
        },
  );
  let enabled = $derived(resolveHolidayEnabled({ now, storedPreference }));
  let animate = $derived(shouldAnimateHoliday({ enabled, reducedMotion, storedPreference }));

  let sparks: SparkParticle[] = [];
  let trailGlints: TrailGlint[] = [];
  let shockwaves: Array<{ x: number; y: number; life: number; maxLife: number }> = [];

  function drawSnowDot(ctx: CanvasRenderingContext2D, flake: SnowflakeParticle, dotGrad: CanvasGradient) {
    const r = flake.radius * 2.1;
    ctx.save();
    ctx.translate(flake.x, flake.y);
    ctx.scale(r, r);
    ctx.globalAlpha = flake.opacity;
    ctx.fillStyle = dotGrad;
    ctx.beginPath();
    ctx.arc(0, 0, 1, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }

  function drawCrystal(ctx: CanvasRenderingContext2D, flake: SnowflakeParticle, haloGrad: CanvasGradient) {
    ctx.save();
    ctx.translate(flake.x, flake.y);
    ctx.rotate(flake.rotation);
    const r = flake.radius;
    const haloR = r * 1.45;
    ctx.save();
    ctx.scale(haloR, haloR);
    ctx.globalAlpha = flake.opacity;
    ctx.fillStyle = haloGrad;
    ctx.beginPath();
    ctx.arc(0, 0, 1, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();

    ctx.globalAlpha = flake.opacity;
    ctx.strokeStyle = '#f8fbff';
    ctx.lineWidth = 0.9;
    ctx.lineCap = 'round';
    const outerTwig = r * 0.34;
    const innerTwig = r * 0.24;
    for (let i = 0; i < 3; i += 1) {
      ctx.beginPath();
      ctx.moveTo(-r, 0);
      ctx.lineTo(r, 0);
      ctx.moveTo(r * 0.56, -outerTwig);
      ctx.lineTo(r * 0.82, 0);
      ctx.lineTo(r * 0.56, outerTwig);
      ctx.moveTo(r * 0.26, -innerTwig);
      ctx.lineTo(r * 0.45, 0);
      ctx.lineTo(r * 0.26, innerTwig);
      ctx.moveTo(-r * 0.56, -outerTwig);
      ctx.lineTo(-r * 0.82, 0);
      ctx.lineTo(-r * 0.56, outerTwig);
      ctx.moveTo(-r * 0.26, -innerTwig);
      ctx.lineTo(-r * 0.45, 0);
      ctx.lineTo(-r * 0.26, innerTwig);
      ctx.stroke();
      ctx.rotate(Math.PI / 3);
    }
    ctx.restore();
  }

  function drawBokeh(
    ctx: CanvasRenderingContext2D,
    flake: SnowflakeParticle,
    warmGrad: CanvasGradient,
    coolGrad: CanvasGradient,
  ) {
    const r = flake.radius * 2.2;
    ctx.save();
    ctx.translate(flake.x, flake.y);
    ctx.scale(r, r);
    ctx.globalAlpha = flake.opacity;
    ctx.fillStyle = flake.warm ? warmGrad : coolGrad;
    ctx.beginPath();
    ctx.arc(0, 0, 1, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
  }

  function drawFourPointSparkle(
    ctx: CanvasRenderingContext2D,
    x: number,
    y: number,
    size: number,
    color: string,
    alpha: number,
  ) {
    ctx.save();
    ctx.translate(x, y);
    ctx.fillStyle = color;

    ctx.globalAlpha = alpha * 0.25;
    const halo = size * 1.45;
    ctx.beginPath();
    ctx.moveTo(0, -halo);
    ctx.quadraticCurveTo(halo * 0.14, -halo * 0.14, halo, 0);
    ctx.quadraticCurveTo(halo * 0.14, halo * 0.14, 0, halo);
    ctx.quadraticCurveTo(-halo * 0.14, halo * 0.14, -halo, 0);
    ctx.quadraticCurveTo(-halo * 0.14, -halo * 0.14, 0, -halo);
    ctx.closePath();
    ctx.fill();

    ctx.globalAlpha = alpha;
    ctx.beginPath();
    ctx.moveTo(0, -size);
    ctx.quadraticCurveTo(size * 0.14, -size * 0.14, size, 0);
    ctx.quadraticCurveTo(size * 0.14, size * 0.14, 0, size);
    ctx.quadraticCurveTo(-size * 0.14, size * 0.14, -size, 0);
    ctx.quadraticCurveTo(-size * 0.14, -size * 0.14, 0, -size);
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  }

  function launchBurst(cxRatio = 0.5, cyRatio = 0.28) {
    const width = window.innerWidth || 1024;
    const height = window.innerHeight || 768;
    const bx = width * cxRatio;
    const by = height * cyRatio;
    sparks.push(...createFireworkBurst(bx, by, 42));
    shockwaves.push({ x: bx, y: by, life: 0.65, maxLife: 0.65 });
  }

  function celebrate() {
    if (!enabled || (reducedMotion && storedPreference !== 'on')) {
      storedPreference = 'on';
      writeHolidayPreference(window.localStorage, true);
    }
    launchBurst(0.28, 0.26);
    window.setTimeout(() => launchBurst(0.7, 0.22), 220);
    window.setTimeout(() => launchBurst(0.5, 0.3), 460);
  }

  function toggleHoliday() {
    const next = !enabled;
    storedPreference = next ? 'on' : 'off';
    writeHolidayPreference(window.localStorage, next);
    if (next) {
      launchBurst(0.45, 0.26);
      window.setTimeout(() => launchBurst(0.62, 0.3), 200);
    } else {
      sparks = [];
      trailGlints = [];
      shockwaves = [];
    }
  }

  onMount(() => {
    storedPreference = readHolidayPreference(window.localStorage);
    const mediaQuery = window.matchMedia('(prefers-reduced-motion: reduce)');
    reducedMotion = mediaQuery.matches;
    const onMotionChange = (event: MediaQueryListEvent) => {
      reducedMotion = event.matches;
    };
    mediaQuery.addEventListener('change', onMotionChange);

    let peakTimer = 0;
    const initialNow = untrack(() => now);
    if (isNewYearPeak(initialNow) && resolveHolidayEnabled({ now: initialNow, storedPreference }) && !mediaQuery.matches) {
      peakTimer = window.setTimeout(() => {
        launchBurst(0.36, 0.24);
        window.setTimeout(() => launchBurst(0.66, 0.28), 240);
      }, 650);
    }

    return () => {
      mediaQuery.removeEventListener('change', onMotionChange);
      if (peakTimer) window.clearTimeout(peakTimer);
      document.documentElement.classList.remove('holiday-active');
    };
  });

  $effect(() => {
    document.documentElement.classList.toggle('holiday-active', enabled);
  });

  $effect(() => {
    if (!animate || !canvas) {
      return;
    }

    const canvasEl = canvas;
    const ctx = canvasEl.getContext('2d');
    if (!ctx) return;

    const snowDotGrad = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
    snowDotGrad.addColorStop(0, 'rgba(255, 255, 255, 1)');
    snowDotGrad.addColorStop(0.55, 'rgba(220, 236, 255, 0.65)');
    snowDotGrad.addColorStop(0.85, 'rgba(140, 172, 212, 0.22)');
    snowDotGrad.addColorStop(1, 'rgba(140, 172, 212, 0)');

    const crystalHaloGrad = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
    crystalHaloGrad.addColorStop(0, 'rgba(235, 246, 255, 0.28)');
    crystalHaloGrad.addColorStop(0.7, 'rgba(155, 185, 222, 0.14)');
    crystalHaloGrad.addColorStop(1, 'rgba(155, 185, 222, 0)');

    const warmBokehGrad = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
    warmBokehGrad.addColorStop(0, 'rgba(255, 226, 138, 1)');
    warmBokehGrad.addColorStop(0.55, 'rgba(244, 176, 84, 0.45)');
    warmBokehGrad.addColorStop(1, 'rgba(244, 176, 84, 0)');

    const coolBokehGrad = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
    coolBokehGrad.addColorStop(0, 'rgba(248, 251, 255, 0.9)');
    coolBokehGrad.addColorStop(0.55, 'rgba(195, 218, 248, 0.35)');
    coolBokehGrad.addColorStop(1, 'rgba(195, 218, 248, 0)');

    let width = window.innerWidth;
    let height = window.innerHeight;
    let dpr = Math.min(window.devicePixelRatio || 1, 2);
    let targetWind = 6;
    let currentWind = 6;
    let lastGlintAt = 0;
    let flakes = createSnowflakes(resolveParticleCount(width), width, height);

    const resize = () => {
      width = window.innerWidth;
      height = window.innerHeight;
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvasEl.width = Math.max(1, Math.floor(width * dpr));
      canvasEl.height = Math.max(1, Math.floor(height * dpr));
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      const count = resolveParticleCount(width);
      if (Math.abs(flakes.length - count) > 8) {
        flakes = createSnowflakes(count, width, height);
      }
    };

    const onPointerMove = (event: PointerEvent) => {
      if (width <= 0) return;
      const normalized = event.clientX / width - 0.5;
      targetWind = normalized * 34;
      const stamp = performance.now();
      if (stamp - lastGlintAt >= 48 && trailGlints.length < 28) {
        lastGlintAt = stamp;
        trailGlints.push(createTrailGlint(event.clientX, event.clientY));
      }
    };

    resize();
    window.addEventListener('resize', resize, { passive: true });
    window.addEventListener('pointermove', onPointerMove, { passive: true });

    let frameId = 0;
    let lastTime = performance.now();
    const startTime = lastTime;

    const frame = (time: number) => {
      const dt = Math.min((time - lastTime) / 1000, 0.05);
      lastTime = time;
      const elapsed = (time - startTime) / 1000;

      if (!document.hidden) {
        currentWind += (targetWind - currentWind) * Math.min(1, dt * 3);
        stepSnowflakes(flakes, width, height, dt, elapsed, currentWind);
        if (trailGlints.length > 0) {
          trailGlints = stepTrailGlints(trailGlints, dt);
        }
        if (sparks.length > 0) {
          sparks = stepFireworkParticles(sparks, dt);
        }
        if (shockwaves.length > 0) {
          let writeIdx = 0;
          for (let i = 0; i < shockwaves.length; i += 1) {
            const wave = shockwaves[i];
            wave.life -= dt;
            if (wave.life > 0) {
              shockwaves[writeIdx] = wave;
              writeIdx += 1;
            }
          }
          shockwaves.length = writeIdx;
        }

        ctx.clearRect(0, 0, width, height);

        for (const flake of flakes) {
          if (flake.kind === 'bokeh') {
            drawBokeh(ctx, flake, warmBokehGrad, coolBokehGrad);
          } else if (flake.kind === 'crystal') {
            drawCrystal(ctx, flake, crystalHaloGrad);
          } else {
            drawSnowDot(ctx, flake, snowDotGrad);
          }
        }

        for (const glint of trailGlints) {
          const alpha = Math.max(0, glint.life / glint.maxLife) * 0.9;
          drawFourPointSparkle(ctx, glint.x, glint.y, glint.size, glint.color, alpha);
        }

        for (const wave of shockwaves) {
          const progress = 1 - wave.life / wave.maxLife;
          ctx.save();
          ctx.globalAlpha = Math.max(0, (wave.life / wave.maxLife) * 0.34);
          ctx.strokeStyle = '#ffe28a';
          ctx.lineWidth = 1.6;
          ctx.beginPath();
          ctx.arc(wave.x, wave.y, 14 + progress * 115, 0, Math.PI * 2);
          ctx.stroke();
          ctx.restore();
        }

        for (const spark of sparks) {
          const fade = Math.max(0, spark.life / spark.maxLife);
          const shimmer = 0.72 + 0.28 * Math.sin(spark.twinklePhase);
          const alpha = fade * shimmer;
          ctx.save();
          ctx.strokeStyle = spark.color;
          ctx.lineCap = 'round';
          ctx.globalAlpha = alpha * 0.26;
          ctx.lineWidth = spark.radius * 2.6;
          ctx.beginPath();
          ctx.moveTo(spark.prevX, spark.prevY);
          ctx.lineTo(spark.x, spark.y);
          ctx.stroke();

          ctx.globalAlpha = alpha;
          ctx.lineWidth = spark.radius * 0.95;
          ctx.beginPath();
          ctx.moveTo(spark.prevX, spark.prevY);
          ctx.lineTo(spark.x, spark.y);
          ctx.stroke();

          ctx.fillStyle = '#fff9eb';
          ctx.beginPath();
          ctx.arc(spark.x, spark.y, spark.radius * 0.85, 0, Math.PI * 2);
          ctx.fill();
          ctx.restore();
        }
      }

      frameId = window.requestAnimationFrame(frame);
    };

    frameId = window.requestAnimationFrame(frame);

    return () => {
      window.cancelAnimationFrame(frameId);
      window.removeEventListener('resize', resize);
      window.removeEventListener('pointermove', onPointerMove);
      ctx.clearRect(0, 0, width, height);
    };
  });
</script>

{#if holidayView}
  <div class="holiday-layer" data-holiday-phase={phase}>
    {#if enabled}
      <div class="holiday-garland-wrap" aria-hidden="true">
        <div class="holiday-garland">
          <svg
            class="holiday-garland-svg"
            viewBox="0 0 1440 96"
            preserveAspectRatio="xMidYMin slice"
            focusable="false"
          >
            <defs>
              <radialGradient id="holiday-glow-gold" cx="50%" cy="50%" r="50%">
                <stop offset="0%" stop-color="#ffe28a" stop-opacity="0.9" />
                <stop offset="40%" stop-color="#f7ec9e" stop-opacity="0.38" />
                <stop offset="100%" stop-color="#ffe28a" stop-opacity="0" />
              </radialGradient>
              <radialGradient id="holiday-glow-amber" cx="50%" cy="50%" r="50%">
                <stop offset="0%" stop-color="#f4b054" stop-opacity="0.9" />
                <stop offset="42%" stop-color="#f4b054" stop-opacity="0.36" />
                <stop offset="100%" stop-color="#f4b054" stop-opacity="0" />
              </radialGradient>
              <radialGradient id="holiday-glow-ivory" cx="50%" cy="50%" r="50%">
                <stop offset="0%" stop-color="#fff9eb" stop-opacity="0.92" />
                <stop offset="42%" stop-color="#ffe8b0" stop-opacity="0.34" />
                <stop offset="100%" stop-color="#fff7df" stop-opacity="0" />
              </radialGradient>
              <radialGradient id="holiday-glow-ruby" cx="50%" cy="50%" r="50%">
                <stop offset="0%" stop-color="#ff8a95" stop-opacity="0.88" />
                <stop offset="42%" stop-color="#e06270" stop-opacity="0.34" />
                <stop offset="100%" stop-color="#e06270" stop-opacity="0" />
              </radialGradient>
              <radialGradient id="holiday-glow-mint" cx="50%" cy="50%" r="50%">
                <stop offset="0%" stop-color="#9cf2cb" stop-opacity="0.85" />
                <stop offset="42%" stop-color="#6ed3a5" stop-opacity="0.32" />
                <stop offset="100%" stop-color="#6ed3a5" stop-opacity="0" />
              </radialGradient>

              <radialGradient id="bauble-gold" cx="34%" cy="30%" r="68%">
                <stop offset="0%" stop-color="#fff8dc" />
                <stop offset="35%" stop-color="#f4ca68" />
                <stop offset="82%" stop-color="#b57a22" />
                <stop offset="100%" stop-color="#70490f" />
              </radialGradient>
              <radialGradient id="bauble-ruby" cx="34%" cy="30%" r="68%">
                <stop offset="0%" stop-color="#ffd9de" />
                <stop offset="36%" stop-color="#d94d5d" />
                <stop offset="82%" stop-color="#871928" />
                <stop offset="100%" stop-color="#4d0b14" />
              </radialGradient>
              <radialGradient id="bauble-emerald" cx="34%" cy="30%" r="68%">
                <stop offset="0%" stop-color="#d9fff0" />
                <stop offset="36%" stop-color="#2b9169" />
                <stop offset="82%" stop-color="#13523b" />
                <stop offset="100%" stop-color="#092d20" />
              </radialGradient>
              <linearGradient id="bauble-cap" x1="0%" y1="0%" x2="100%" y2="0%">
                <stop offset="0%" stop-color="#b88836" />
                <stop offset="50%" stop-color="#fae094" />
                <stop offset="100%" stop-color="#9a6e24" />
              </linearGradient>
            </defs>

            {#each pineNeedles as needle, idx (`p-${idx}`)}
              <line
                class="holiday-pine-needle"
                x1={needle.x1}
                y1={needle.y1}
                x2={needle.x2}
                y2={needle.y2}
                stroke={needle.color}
                stroke-width={needle.width}
                stroke-linecap="round"
              />
            {/each}

            <path
              d={cordPath}
              fill="none"
              stroke="rgba(16, 56, 42, 0.85)"
              stroke-width="4.6"
              stroke-linecap="round"
            />
            <path
              d={cordPath}
              fill="none"
              stroke="rgba(243, 210, 125, 0.68)"
              stroke-width="1.35"
              stroke-linecap="round"
            />

            {#each ornaments as orn, idx (`o-${idx}`)}
              <g class="holiday-ornament" style={orn.style}>
                <line
                  x1={orn.x}
                  y1={orn.topY}
                  x2={orn.x}
                  y2={orn.lineY2}
                  stroke="rgba(243, 210, 125, 0.65)"
                  stroke-width="0.95"
                />
                {#if orn.kind === 'star'}
                  <path
                    d={orn.starPath}
                    fill="url(#bauble-gold)"
                    stroke="#fff6d4"
                    stroke-width="0.55"
                  />
                {:else}
                  <rect
                    x={orn.capX}
                    y={orn.capY}
                    width="5.2"
                    height="3.2"
                    rx="1"
                    fill="url(#bauble-cap)"
                  />
                  <circle cx={orn.x} cy={orn.dropY} r={orn.radius} fill={orn.fillUrl} />
                  <ellipse
                    cx={orn.glintCx}
                    cy={orn.glintCy}
                    rx={orn.glintRx}
                    ry={orn.glintRy}
                    transform={orn.glintTransform}
                    fill="rgba(255, 255, 255, 0.52)"
                  />
                {/if}
              </g>
            {/each}

            {#each bulbs as bulb, idx (`b-${idx}`)}
              <line
                x1={bulb.cx}
                y1={bulb.socketY}
                x2={bulb.cx}
                y2={bulb.socketY2}
                stroke="rgba(243, 210, 125, 0.6)"
                stroke-width="1"
              />
              <rect
                x={bulb.capX}
                y={bulb.capY}
                width="3.2"
                height="2.4"
                rx="0.7"
                fill="url(#bauble-cap)"
              />
              <circle
                class="holiday-bulb-halo"
                cx={bulb.cx}
                cy={bulb.cy}
                r="14"
                fill={bulb.haloFill}
                style={bulb.style}
              />
              <ellipse
                class="holiday-bulb-core"
                cx={bulb.cx}
                cy={bulb.cy}
                rx="2.3"
                ry="3.1"
                fill={bulb.color}
                style={bulb.style}
              />
            {/each}
          </svg>
        </div>
      </div>

      <div class="holiday-sky-stars" aria-hidden="true">
        {#each stars as star, idx (`star-${idx}`)}
          <svg
            class="holiday-star"
            viewBox="0 0 24 24"
            fill="currentColor"
            style={star.style}
          >
            <path d="M12 2L14.2 9.8L22 12L14.2 14.2L12 22L9.8 14.2L2 12L9.8 9.8L12 2Z" />
          </svg>
        {/each}
      </div>

      <canvas class="holiday-canvas" aria-hidden="true" bind:this={canvas}></canvas>
    {/if}

    <div class="holiday-controls" role="region" aria-label={holidayView.copy.badge}>
      {#if enabled}
        <button
          type="button"
          class="holiday-celebrate-btn"
          onclick={celebrate}
          aria-label={holidayView.copy.celebrateLabel}
          title={holidayView.copy.celebrateLabel}
        >
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594Z" />
            <path d="M20 2v4" />
            <path d="M22 4h-4" />
          </svg>
          <span class="holiday-badge-text">{holidayView.badgeText}</span>
        </button>
      {/if}
      <button
        type="button"
        class="holiday-toggle-btn"
        onclick={toggleHoliday}
        aria-label={enabled ? holidayView.copy.disableLabel : holidayView.copy.enableLabel}
        title={enabled ? holidayView.copy.disableLabel : holidayView.copy.enableLabel}
        aria-pressed={enabled}
      >
        {#if enabled}
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M18 6 6 18" />
            <path d="m6 6 12 12" />
          </svg>
        {:else}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <line x1="2" x2="22" y1="12" y2="12" />
            <line x1="12" x2="12" y1="2" y2="22" />
            <path d="m20 16-4-4 4-4" />
            <path d="m4 8 4 4-4 4" />
            <path d="m16 4-4 4-4-4" />
            <path d="m8 20 4-4 4 4" />
          </svg>
        {/if}
      </button>
    </div>
  </div>
{/if}
