# CaptionShot landing page: DIRECTION

## Brief (from Alok, 2026-12-09)
- **What:** a one-page marketing site for CaptionShot. It is static HTML that Alok hosts himself on Hostinger, so there is no build step and no framework.
- **One job:** in ten seconds a Windows user understands "Snipping Tool, but it lets you explain the shot", and presses **Download for Windows**.
- **Positioning:** "the best alternative to Windows Snipping Tool". The comparison only claims what Microsoft's own pages confirm Snipping Tool lacks (checked 2026-12-09; sources below).
- **Feel (his words):** minimalist + neumorphism. He accepted: soft extruded surfaces, but all text and controls at full contrast (6A).
- **Roadmap:** building in public, with the 8 items he accepted (1A).
- **Images:** real app renders, plus about 3 images made in ChatGPT in his Chrome (4B).
- **Exists:**
  - the logo: a cobalt squircle with white corner brackets, a red dot and a white bar;
  - the app's "Slide mount" look: cobalt #1d3ff2, a white mount and caption card;
  - the Mukta font (OFL) for Hindi;
  - the README header art.
- **Also coming:** "CaptionShot for Chrome" is being built in another session. The page links to it once it is published.

## Snipping Tool facts (Microsoft support article + Windows Insider blog, read 2026-12-09)
**Snipping Tool has:**
- pen, highlighter and shapes (rectangle, oval, line, arrow);
- emoji;
- OCR "Text actions" and Quick Redact for emails and phone numbers;
- video snips and GIF export;
- a 1–5 s delay and rectangle, window, full-screen and freeform modes;
- a choice of auto-save folder.

**Not documented in Snipping Tool:**
- curved arrows that follow your drag;
- a caption bar below the image;
- a date or window-title stamp;
- combining several shots into one image;
- a custom capture hotkey;
- Hindi typing.

Typed text needs a hand-off to Paint.

**So the page never says Snipping Tool can't** do OCR, recording or delay. It says "Snipping Tool is great at grabbing. CaptionShot is for explaining."

## The default being refused
- **Screenshot-tool sites** (ShareX, Greenshot, Lightshot, Snagit) share a feature grid of 12 line icons, a dark or system-blue hero with a tilted screenshot, a download button and a changelog.
- **The neumorphism default** is #e0e5ec everywhere: every element extruded, grey text on grey, a pill toggle and a "soft UI kit" look with nothing to look at.
- **Slop faces this brief falls into:**
  - the "soft white card holding a slice of dashboard";
  - flat pictogram feature rows;
  - neumorphism as a component library instead of a page.

## Construct taste used
`product-is-hero` (Rota: a light grey board that runs itself, one hot colour) + `one-hot`. The product itself runs the first screen: the real capture flow plays by itself.

## Three first screens (`explore/a|b|c.html`, shots in `shots/explore-*`)
| | A · Soft desk | B · The key | C · Marked-up headline |
|---|---|---|---|
| Concept | The product runs by itself in a soft tray | Print Screen is a giant neumorphic key that presses itself | The headline *is* a CaptionShot: highlighted, arrowed, with a caption bar wiping in under it |
| Ground | cool light grey #e3e7ee | dark graphite #22252c | near-white #f1f2f4 |
| Type | Onest | Sora | Bricolage Grotesque 800 |
| Accent | cobalt (logo) | red (logo dot, lit) | highlighter yellow + arrow red |
| Richness | the product UI (app render) | 3D object (keycap) | shape (marks drawn on type) |
| Motion | arrow draws, caption types, Copy presses in | key presses, the lamp lights, a shot slides out | highlight sweeps, arrow draws, caption wipes in |

**Pick: C, with parts of A and B.**
- **From C:** the first screen. It's the most memorable, and it shows the idea (a caption under the shot) without asking anyone to read a screenshot.
- **From A:** the live product tray becomes section 2, because people need to see the real app.
- **From B:** the neumorphic PrtSc keycap becomes the float crossing the hero frame's edge.
- **Why A lost as a hero:** a big centred headline over a product shot is the category default.
- **Why B lost:** dark plus a red lamp uses two rut items, and on its own the key says "keyboard app", not "captions".
- **Copy fix:** all three headlines were two-beat aphorisms. The final one is a single specific sentence.

## Alok's pick: B · The key (2026-12-09, his answer "B")
I took "B" to mean direction B, not "I prefer another".

### Build decisions
- **Type: Sora** (self-hosted variable woff2, 34 KB). It's wide and geometric with open counters, so it reads like keycap legends; that is the page's object. **Mukta 500** (Devanagari subset, 106 KB) is used only for Hindi, and it's the app's own Hindi face.
- **Ground:** graphite #202329, neumorphic: light from the top left, raised = `-8 -8 20 #2c3038, 10 10 24 #121418`, sunk = the inset pair.
- **Colour:** each colour belongs to one object, plus white for captions.
  - Red #ff453a is the key's lamp, the drawn marks and "built in."
  - #d92d24 is used only on the Download buttons (white text measures 4.8:1).
  - White is the caption card, as in the app.
  - Cobalt appears only inside the app screenshots.
- **Neumorphism with a meaning:** a pressed (inset) element has happened, a raised one hasn't yet. That applies to the roadmap keys (shipped vs planned), the step keys pressing in turn, and the PrtSc key.

### Images (ChatGPT web, in Alok's Chrome, one chat, 3 images)
**Art direction:** a low-light graphite room, one red point of light, 35 mm, shallow depth of field, fine grain, slightly desaturated, no text.
- `key.webp` (finger on the key, red LED): the "Print Screen, upgraded" band
- `dev.webp` (developer from behind): the "who it's for" card, captioned as a CaptionShot
- `teacher.webp` (teacher in profile): the "who it's for" card, with a Hindi caption

The originals are in `ex-captions/app-design/landing-originals/`.

### Layering plan
1. **Hero:**
   - ground: graphite;
   - subject: the headline + the neumorphic PrtSc key in its well;
   - float: a real CaptionShot output (cropped app render + Hindi caption) slides out of the key and crosses the well's edge toward the headline.
2. **How it works:** the app render sunk in a raised tray; red marks draw on it; five step keys press in sequence.
3. **Photo band:** a full-bleed key photo with the text on its quiet right third.
4. **Comparison:** one raised slab, and a sunk "where Snipping Tool is better" card.
5. **Who:** two photos mounted as captioned shots, the second offset lower.
6. **Roadmap:** keys, pressed = shipped, raised = planned; the in-progress one has a red rim.
7. **Download:** a raised slab with the PowerShell line in a sunk well.

### Rut items used (finish.md §7)
- **Dark ground:** the keycap needs a dark material, as Alok picked.
- **Red accent:** the logo's own red dot. It's the lamp, not decoration.
- **Split hero:** answered by the float. The captioned shot crosses the key well's edge and points at the headline. On phones it stacks, with the key under the CTA.
