<script lang="ts">
  import {
    CircleHelp,
  MonitorPlay,
    Gamepad2,
    Unplug,
    Monitor,
    RefreshCw,
    TriangleAlert,
    CheckCircle2,
    ExternalLink,
    LifeBuoy,
    Cpu,
  } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import Button from "$lib/components/ui/Button.svelte";

  const topics = [
    {
      id: "pad-dead",
      icon: Gamepad2,
      title: "Controller connected but nothing moves in-game",
      lead: "Windows still lists a pad on XInput slot 0, but that slot is a stuck ghost from an old reconnect. Every build fails the same way — Larp, Vodka, and other launchers included.",
      steps: [
        "Unplug the pad (or turn it off / pull the USB dongle).",
        "Open Device Manager → View → Show hidden devices.",
        "Under Xbox peripherals / Human Interface Devices, remove greyed-out “Xbox Gaming Device” entries and any leftover “XINPUT compatible HID” / “Synthetic Gamepad” leftovers you do not use.",
        "Open Game Controllers (Win+R, then joy.cpl). If a controller remains with frozen needles, Remove it.",
        "Plug the pad back in (or wake it with the Xbox / PS button) and confirm the needles move in joy.cpl.",
        "In this launcher, Settings → Controls should be Auto unless you mean to force Keyboard.",
        "Start the game again.",
      ],
      note: "Turtle Beach, Gamesir, and other Xbox-look pads often show up as “Xbox Gaming Device” with a vendor id such as VID_10F5 — that is normal. The problem is duplicate Unknown copies of the same pad, or a dead fake Xbox 360 device occupying slot 0.",
    },
    {
      id: "pad-steal",
      icon: Unplug,
      title: "Pad works until I bump the mouse",
      lead: "On builds that read bindings.ini (Vodka and forks), mouse and keyboard stay enabled by default. A small mouse move can flip prompts / focus away from the pad.",
      steps: [
        "Close Steam (Steam Input) and remappers such as DS4Windows / reWASD while you play.",
        "On the build’s Controls tab, leave Native 1:1 mouse aim on only if you use mouse; turn it off for pad-only sessions if the build keeps stealing focus.",
        "Set on-screen prompts to Auto or Xbox / PlayStation to match the pad you hold.",
        "Do not set the launcher Controls mode to Keyboard unless you want mnk forced.",
      ],
      note: "Vodka has no LARP_CONTROLS switch; it follows bindings.ini and SDL. LarpCity uses XInput + LARP_CONTROLS (Auto prefers a connected pad).",
    },
    {
      id: "steam",
      icon: Monitor,
      title: "Steam or a remapper is running",
      lead: "Steam Input and pad remappers can claim the controller so the build sees a dead or duplicated device.",
      steps: [
        "Fully quit Steam (tray icon → Exit).",
        "Quit DS4Windows, BetterJoy, reWASD, HidHide, and similar tools.",
        "Reconnect the pad, check joy.cpl, then start from this launcher.",
      ],
      note: "PC Setup warns when Steam is running. The same advice applies to every PortWatch build.",
    },
    {
      id: "steam-shortcut",
      icon: MonitorPlay,
      title: "Start a build from Steam or a desktop shortcut",
      lead: "The same start as Play, including the Series S or Series X choice for that one start. The console you saved in the launcher stays as it is.",
      steps: [
        "In Steam: Add a Game → Add a Non-Steam Game, and pick TZ-VI Launcher.exe.",
        "In that game's Properties, Launch Options, put: --play vodka --console x --exit-on-close",
        "--play is the installed build's id, its name, or the repository name (vodka, larp, larpcity).",
        "--console s is Series S. --console x is Series X. Leave it off to use the saved choice.",
        "--exit-on-close shuts the launcher when the game ends, so Steam sees the session end.",
      ],
      note: "A desktop shortcut uses the same line after the exe. The build has to be installed already.",
    },
  ];
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <h1 class="page-title flex items-center gap-3"><span class="icon-well"><CircleHelp /></span>Help</h1>
  <p class="mt-1 mb-6 max-w-2xl text-muted">
    Common problems that look like a launcher bug but sit on the PC or the pad. Every PortWatch build on the Builds list is treated the same — install, play, settings, and fixes below apply across them.
  </p>

  <section class="panel rise mb-5 flex flex-wrap items-start gap-4 p-5" style="--i: 0">
    <span class="grid size-10 shrink-0 place-items-center rounded-lg bg-warn/15 text-warn"><TriangleAlert class="size-5" /></span>
    <div class="min-w-0 flex-1">
      <p class="font-display text-[18px] leading-tight font-bold tracking-wide uppercase">Quick check</p>
      <p class="mt-1 text-[13px] text-muted">
        If the pad fails in this launcher <em>and</em> in an older copy, or in joy.cpl, it is not a TZ-VI setting. Fix Windows first, then come back.
      </p>
      <div class="mt-3 flex flex-wrap gap-2">
        <Button size="sm" onclick={() => app.open("crash")}><LifeBuoy class="size-3.5" />Crash helper</Button>
        <Button size="sm" variant="ghost" onclick={() => app.open("system")}><Cpu class="size-3.5" />System / PC Setup</Button>
        <Button size="sm" variant="ghost" onclick={() => app.open("settings")}><RefreshCw class="size-3.5" />Launcher settings</Button>
      </div>
    </div>
  </section>

  <div class="flex flex-col gap-4">
    {#each topics as t, i (t.id)}
      {@const Icon = t.icon}
      <section class="panel rise p-0" style="--i: {i + 1}" data-jump={t.id}>
        <div class="flex items-start gap-4 border-b border-line px-5 py-4">
          <span class="grid size-9 shrink-0 place-items-center rounded-lg bg-accent/15 text-accent-strong"><Icon class="size-4" /></span>
          <div class="min-w-0">
            <p class="font-display text-[17px] leading-tight font-bold tracking-wide uppercase">{t.title}</p>
            <p class="mt-1 text-[13px] text-muted">{t.lead}</p>
          </div>
        </div>
        <ol class="divide-y divide-line px-5">
          {#each t.steps as step, n (n)}
            <li class="flex gap-3 py-3 text-[13px]">
              <span class="num mt-0.5 w-5 shrink-0 text-right text-[12px] font-semibold text-accent-strong">{n + 1}</span>
              <span class="text-fg/90">{step}</span>
            </li>
          {/each}
        </ol>
        {#if t.note}
          <p class="border-t border-line bg-black/15 px-5 py-3 text-[12px] text-muted">{t.note}</p>
        {/if}
      </section>
    {/each}
  </div>

  <section class="panel rise mt-5 p-5" style="--i: 4">
    <div class="flex items-start gap-3">
      <CheckCircle2 class="mt-0.5 size-4 shrink-0 text-ok" />
      <div>
        <p class="font-medium">Still stuck?</p>
        <p class="mt-1 text-[13px] text-muted">
          After cleaning ghosts, a reboot can finish removing a fake Xbox 360-style device. Then wake the pad, confirm joy.cpl moves, and Play.
          Crash codes and shader issues stay on Crash helper; PortWatch scores stay on PortWatch.
        </p>
        <div class="mt-3 flex flex-wrap gap-2">
          <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl("https://github.com/Okaf6/TZ-VI-Launcher/issues"))}>
            Report a problem
            <ExternalLink class="size-3" />
          </Button>
        </div>
      </div>
    </div>
  </section>
</div>
