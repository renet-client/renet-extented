# ReNet Extented Features

All extended settings are available in **Settings → Extented** and organized into three tabs: **Visuals**, **QoL**, and **Network & Input**. Additional key binds live in **Settings → Controls → ReNet Extented**.

## Visuals

### Font

- Choose from additional bundled fonts or open the custom fonts folder directly from the menu to add your own.
- Font changes apply immediately without restarting the client.
- Adjust the global interface and HUD font size from `70%` to `150%`.

### Tee & Hammer

- **Hammer mode**: keep standard hammer behavior, rotate the hammer toward your cursor, or rotate it with gun-style recoil and hand rendering.
- **White feet**: draw custom-colored tee feet using crisp white foot textures.

### Hammer hit

Replaces the standard hammer hit effect with custom animated effects:

- Choose from 5 visual styles: **Shockwave Nova**, **Magic Circle**, **Particle Burst**, **Blackhole Implosion**, and **Directional Slash** (aligned to the strike direction).
- Pick the effect color from your tee color, the hit player's color, or a custom color.
- Adjust the effect size (`50%` to `200%`).

### Jump height

Shows a vertical indicator from your tee up to its maximum jump apex so you can judge jump clearance before jumping.

- Customize the line color, thickness, and opacity.
- Optionally stop the indicator at overhead ceilings instead of showing full physical jump height.
- Optionally hide the indicator when you have no air/double jump left.
- Can also be toggled or held via the **Show jump height** key bind.

> [!NOTE]
> Some servers or communities disallow jump height indicators. Only enable this feature where it is allowed.

### Nameplates

- **Ping indicator**: display player latency next to nameplates as a colored **Circle**, **Numbers** (`ms`), or mobile-style **Signal** bars, placed on either the **Left** or **Right** of the name.
- **Country flags**: show each player's country flag next to their nameplate when a non-default country is set.

### HUD

- **Weapon bar switch animation**: animates the HUD weapon bar with smooth spring scaling, bounce on switching active weapons, fade transitions, and horizontal sliding on pickup or drop (**Off**, **Reduced**, or **Full**).

### Emote wheel

- Adjust the opening and closing animation speed (`0–1000 ms`, or turn animation off).
- Switch between **Standard** opening and clockwise **One by one** animation.
- Enable **Enlarge on hover** to scale and nudge the hovered emote, with a separate **Hover animation speed** slider.

### Detailed votes

- **Voter count**: adds a compact bar right below the vote panel showing green `yes` votes on the left, `unvoted / total` in the center, and red `no` votes on the right.
- **Enhanced vote bar**: makes the vote progress bar taller and clearer with a darker track and `yes` / `no` percentages shown inside the filled sides when space allows.

### Frozen tees

Displays a live HUD panel showing players as frozen or active tee portraits:

- Choose between **Horizontal**, **Vertical left**, or **Vertical right** layouts.
- Show player skins or clean silhouettes, and optionally filter to **Only in team**.
- Show an optional counter (`Off`, `Alive / Total`, or `Frozen / Total`) and adjust portrait size and maximum rows/columns.

### Tile outlines

Highlights map tiles with crisp colored borders so freeze, kill, and teleport boundaries are easier to read:

- Toggle outlines independently for **Solid**, **Freeze**, **Unfreeze**, **Kill**, and **Tele** tiles.
- Customize border width and color (with transparency) for each tile type.
- Optionally show outlines **Only in entities** mode.

### RGB colors

Applies animated color effects to **Tees**, **Weapons**, **Hook**, and optionally **Other players**:

- Choose from **Rainbow**, **Pulse**, **Darkness**, and **Random** modes.
- Adjust the color cycling speed.

### Tee tail

Draws smooth motion trails behind your tee (and optionally **Other players**):

- Choose from 5 trail styles: **Simple**, **Sparkle pixels** (with density, particle size, spread, and twinkle speed controls), **Neon glow**, **Helix** (`2–4` strands), and **Plasma orbs**.
- Color the trail using a **Solid** custom color, **Tee color**, **RGB**, or **Speed**-based coloring.
- Customize trail width, length, opacity, **Fade**, and **Taper**.

### Cursor draw

Draw freehand notes or paths directly in the game world background at your cursor:

- Customize brush color, stroke width, optional auto-fade timer, and maximum stored strokes.
- Use the **Clear** button in settings or bind **Draw at cursor**, **Erase cursor drawings**, and **Clear cursor drawings** in **Controls**.

### Player indicators

Draws directional markers (circles or mini tees) around your camera/player pointing toward other players:

- Filter targets with **Freeze only**, **Team only**, and **Hide visible** (hide players already on screen).
- Configure separate colors for **Alive**, **Freeze**, and **Saving** states, plus indicator size, opacity, and distance-based offset scaling.
- Optional **Smooth animations**, **Indicator trail**, and **Event reactions** (pulses when players unfreeze, get hit, or are saving).

## QoL

### Misc

- **Hide join info**: hides the automatic MOTD popup when joining a server (you can still view server info from the menu).
- **Always show cursor in TAB**: automatically unlocks the cursor whenever you open the scoreboard.
- **Select hammer on connect**: automatically switches to Hammer when connecting to a server.

### Info panel

Replaces the default right-side movement info box with a fully customizable HUD card:

- **9 live metrics**: **Local time**, **Race time**, **FPS**, **Ping**, **Prediction**, **Position**, **Velocity**, **Angle**, and **Zoom**.
- **Interactive preview**: drag rows in settings to reorder them, click any row to configure its options, hover to hide an item, or click `+` chips below the preview to add items back.
- **Icons & labels**: toggle item icons on or off, move icons to the **Left** or **Right** (behind values), switch labels between **Short**, **Full**, and **Hidden**, enable **Group dividers**, and enable **Dynamic colors** (for ping, velocity changes, and low race timer).
- **Style & Layout**: choose **Bottom**, **Center**, or **Top** anchor, vertical offset, width, **Auto-fit width**, font size, corner rounding, background/text/label colors and opacity, and an optional colored **Accent bar**.
- **Per-item formatting**: toggle 12-hour clock, seconds, and UTC timezone offset; choose `Current / Average / Max` FPS; toggle `"ms"` suffixes for ping and prediction; and switch coordinates/velocity between **Single line** and **Separate X/Y**.

### Enhanced chat

Configurable chat improvements with individual switches for every option:

- **Remove `***` prefix from server messages**: hides the leading `*** ` from server system lines for cleaner reading.
- **Remove `—` prefix from echo messages**: hides the leading `— ` from local echo/client messages.
- **Hide client IDs in chat**: hides client ID prefixes inside the chat feed without affecting IDs in the scoreboard, spectator menu, or info panel.
- **Message-type colored bar on left**: draws a thin rounded vertical accent bar along the left edge of each message bubble matching its message type color (system, client, highlight, team, or regular chat), leaving the outer top-left and bottom-left rounded corners visible while merging consecutive messages of the same color into one continuous bar.
- **Gap between bubbles**, **Bubble rounding** & **Bubble opacity**: separates consecutive chat lines into distinct bubbles (`0–6 px` gap), lets you adjust corner rounding (`0–100%`), and lets you override chat bubble background opacity (`0–100%`).
- **Right-click message actions**: unlocks the mouse cursor while chat is open, highlights the hovered/selected bubble, and lets you right-click any bubble for **Copy**, **Translate** (placeholder for upcoming translation), or **Mute** / **Unmute**.
- **Select chat text (`Ctrl+C`)**: drag across chat bubbles with Left Mouse Button to select message text (including player names and IDs) and copy it via `Ctrl+C`, or drag across text inside the chat input line (`Ctrl+C`, `Ctrl+V`, `Ctrl+X`).
- **Multi-select messages**: holding its bound key while chat is open lets you toggle or drag-select multiple bubbles and right-click to run **Copy**, **Translate**, or **Mute** across all selected messages.
- **Player mention picker**: while chat is open, holding your bound key opens a spectator-style player grid showing teams and skins; hovering a player and releasing the key (or clicking) inserts their name into the chat input.
- **Command suggestions on `/`**: typing `/` or `/prefix` opens a navigable list of server commands above the input line that you can browse with **Up**/**Down** arrows, scroll/hover/click with the mouse, or insert via **Tab** / **Enter**, plus shows parameter and description hints while typing arguments.
- **Fix wrong layout in `/commands`**: automatically converts a `/command` typed in the wrong keyboard layout (such as `/еуфь 86` -> `/team 86`) when it matches a server command, leaving command arguments and ordinary chat messages untouched, and shows matching suggestions while typing.
- **Show active keyboard layout**: displays a live layout code badge (such as `EN`, `RU`, `DE`) to the left of the chat prefix (`All:` / `Team:`) and shifts the input line slightly right, updating automatically when you switch OS layouts.
- **Chat scroll** & **Scrollbar position**: lets you hover over open chat and scroll through the full current server session history with the mouse wheel or by dragging/clicking the scrollbar, and lets you place the scrollbar on the **Left** or **Right**. Session history is stored temporarily only for your active server connection and deleted when you disconnect or exit the game.
- **Smooth chat animations**: separate toggles to animate opening/closing/expanding the chat, incoming and shifted chat feed messages, per-character typing and erasing transitions in the input line, and smooth cursor movement.

### Enhanced chat: Translation

Translates both incoming chat messages and your own outgoing messages into any target language:

- **Provider**: switch between **Google** and **LibreTranslate** (with optional **LibreTranslate URL** and **LibreTranslate API key** fields when LibreTranslate is selected).
- **Your language**: choose **As in client** (follows your active client language automatically) or pick any language supported by the client for incoming translations.
- **Translate command**: configure the outgoing command prefix (default `!t`). Start a message with `<command> <ISO 639-1 language code> <message>` (for example `!t en Привет`, `!t ru Hello`, `!t de Привет`, or regional codes like `zh-CN`, `zh-TW`, `pt-BR`) and press **Enter** to translate before sending, or bind **Open translate chat** in **Controls** to open chat with the command pre-filled. While translating, the input shows **Translating...**; closing chat or editing/erasing cancels the request and restores your text. Once ready, the translated text replaces your input without the prefix so you can review, edit, or undo back to the original text via `Ctrl+Z` (or a custom bind in **Controls**).
- **Instant send**: when enabled, using the translate command closes the chat immediately and sends the translated message automatically as soon as the translation finishes.
- **Right-click Translate action**: right-click any message bubble (or multi-select several messages) and click **Translate** to translate in place or toggle back to the original text.

## Network & Input

### Input prediction

Reduces visual input delay by projecting your movement and hook position ahead across predicted ticks:

- **Prediction modes**: choose **Off** or pick from **TClient**, **Best**, **Saiko**, **Delta**, **F**, **Cloud**, **Meow**, **Snow**, **Next**, **AClient**, **aX30**, **aXv2**, and **aXv3**.
- **Mode offset & tuning**: adjust the lookahead amount (`ms` for **TClient**, `0.01 ticks` for tick-based modes, or fine `0.001 ticks` steps for **F**), plus **Offset smoothing** (**Best**) and **Latency compensation** (**Best** and **AClient** modes).
- **Combinable modifiers**: mix and match on top of any active mode:
  - **Trajectory**: choose **Auto**, **Linear**, **Cubic**, **Smooth**, **Catmull-Rom**, **Monotone Hermite**, or **Harmonic PCHIP** (plus an **Auto curve** preset when using **Auto** with **Best** or **AClient**).
  - **Adaptive jitter**: dynamically adjust prediction offset based on **Ping variance**, **RTT + Snap jitter**, **EWMA + Loss**, or **Auto**.
  - **Boundary filter**: prevent visually extrapolated tees from clipping into solid walls or freeze tiles (**Auto**, **Line clamp**, **Binary probe**, **Axis wall-slide**, or **Off**).
  - **Hook & other players**: enable a **Separate hook offset**, inherit the hook offset onto hooked players (**Snow hook link**), toggle **Predict other players** with an optional separate offset, **Only frozen other players**, and **Others smoothing** (**Auto**, **Immediate**, or **Smoothed**).

### Input enhancements

- **Sub-tick aiming**: enables finer mid-tick aim updates, or when disabled lets you enable **Repredict on mid-tick hook direction change (may lag)**.
- **Always repredict every frame**: refreshes local physics prediction on every rendered frame instead of only on new ticks or input changes.
- **Input debounce**: preserves ultra-short key presses (shorter than one 20 ms tick) for movement, jump, and hook so quick taps are never lost.
- **Snap Tap (A/D priority)**: when both Left and Right are held, automatically prioritizes the key you pressed most recently, with an adjustable **Switch delay** (`0–200 ms`).
- **A/D micro-tap (short step)**: guarantees brief Left/Right taps walk smoothly for a configurable duration (**1–5 ticks**, so ultra-fast taps are never dropped), configurable for **Always**, **Ground only**, or **Air only**, without interrupting normal walking when holding the key.

### Gores mode

Helps with rapid hammer-while-gun gameplay:

- When Hammer is selected, keeps the Gun equipped between hits. Each fire input switches to Hammer for one strike and automatically returns to Gun after reloading.
- Adjust the extra **Return delay** (`0–500 ms`) after reload before switching back.
- **Buffer next hit**: queues at most one extra click during hammer reload so rapid clicks still fire cleanly without building an unwanted backlog.
- **Show hammer in HUD**: displays Hammer as the selected weapon in your HUD even while Gun is held between hits.
- **Notify on hammer switch**: briefly displays an animated top-center pill bubble (**Hammer active** / **Hammer inactive**) whenever your logical Gores hammer state switches, with an adjustable **Notification duration** (`50–2000 ms`, default `200 ms`).

### Anti Latency Tools

- Quick slider for **Prediction margin** (`10–75 ms`, unclamped) plus **Auto prediction margin**, which adjusts margin automatically from your ping and connection jitter.
- **Fast map download (0.6)**: speeds up map downloads on 0.6 servers by requesting chunks in pipelined batches with an adjustable **Chunk window** (`10–500`).
- **Remove prediction & antiping in freeze**: smoothly fades out prediction and antiping while your tee is frozen, with configurable **Wait before disabling** and **Transition duration** timers.
- **Don't predict other players if you are frozen**: switches other tees to their unpredicted server positions while you are frozen.
- **Adjust prediction margin while frozen**: applies a separate **Frozen margin** while your tee is frozen.

### Anti Ping Smoothing

- Quick toggles and sliders for standard Anti-Ping prediction (**Enable Anti-Ping**, **Other players**, **Predict grenades**, **Predict weapons**, **Predict gunfire**, **Use pre-inputs**, **Smooth other players**, **Anti-Ping limit**, and **Anti-Ping percent**).
- **Use new smoothing algorithm**: uses an improved motion-uncertainty algorithm when predicting other players, tunable with **Optimistic prediction in stable direction**, **Remember instability for longer**, and **Uncertainty duration**.

### World & Effects Prediction

- **Predict DDNet teleports**: predicts DDNet teleport tiles locally when they have a single destination.
- **Predict death tiles** and **Predict teleports to death**: show death particle effects immediately when touching death tiles or teleports whose exits lead into death tiles.
- **Predict others death effects**: also show predicted death tile particle effects for other players.
- **Predict Gores grenade teleport**: predicts Gores weapon-teleport tile behavior for grenade projectiles.
- **Vanilla hammer wall fix**: prevents false hammer-hit feedback when aiming through solid walls on Vanilla servers.

## Controls

### ReNet Extented key binds

In **Settings → Controls**, the **ReNet Extented** section lets you bind keys for:

- **Show jump height**
- **Draw at cursor**
- **Erase cursor drawings**
- **Clear cursor drawings**
- **Chat player picker**
- **Chat multi-select**
