# CaptionShot landing: critique log

## Round 1 (shots/r3), independent critic
Scores (1–15): 4, 4, 3, 3, 3, 3, 4, 3, 3, 3, 2, 3, 4, 4, 3. Five lines at 4 or above. Not done.

### Done in round 2
- **Phone hero recomposed:** the headline, then the key at 200 px with the captioned shot, a one-line sub and Download, all within 390×660. "Compare" moved to a link in the meta line.
- **Comparison on phones:** each row stacks with its own labels, so there's no sideways scroll. The panel is flat with a hairline.
- **Neumorphism means one thing:** only keys are raised. Panels are flat with an 8% hairline. Shipped = pressed + lamp lit; next = raised + lamp dark; in progress = lamp pulsing (the red outline is gone). The legend is now two mini keys.
- **Roadmap as a keyboard:** 4 shipped keys with the version as the legend, then 9 next keys with one word each.
- **Hero:**
  - display type is 116 px at −0.048em;
  - the lamp is 20 px and the key face is lit red from it;
  - 3.5% grain over the ground;
  - the shot is cropped to the price row, so the circled overflow is readable;
  - the sub is one sentence.
- **Copy:** "Keeps the key you already press." and "What CaptionShot adds that Snipping Tool doesn't."
- **l10n:** the button label shrinks under 560 px.

### Declined, with reasons
- **Cut the roadmap to 5 keys + "8 more on GitHub":** Alok accepted the full 8-item roadmap for the page, so every item stays visible as a key.
- **Card overlapping "explanation" on desktop:** at 1440 that spot is where the key's legend sits. The float crosses the key-well's edge instead, and the split hero is a rut item written up in DIRECTION.md.
- **Logo tile in cobalt:** it's the product's real logo, not a page colour.
- **Composite captioned screens onto the photo monitors:** that would make generated photos look like real product use. The photos stay as mood, and the captions say what each person is working on.

### Warns answered
- **Sora flagged as a default-reach font:** reason in DIRECTION.md (keycap-legend letterforms).
- **26 shadows:** the keys are the neumorphic objects; panels have no shadow.
- **Split hero:** see above.
- **l10n-phone pseudo-locale wrap:** the page is English only, and the label wraps to two centred lines.

## Round 2 (shots/r4)
Scores: 4, 4, 3, 4, 4, 4, 4, 3, 3, 2, 3, 3, 4, 4, 3. Eight lines at 4 or above. Craft dropped because the PowerShell block collapsed on phones (my phone rule set the Copy button to 100% width inside a flex row).

## Round 3 (shots/r5)
Scores: 4, 4, 4, 4, 4, 4, 4, 4, 4, 3, 4, 3, 4, 4, 3. Twelve lines at 4 or above. Craft was the only required line below 4, because the card covered Compare on short laptop screens.

## Round 4 (shots/r6): done by the stop rule
Scores: 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 3, 4, 4, 3. Thirteen lines at 4 or above, all six required lines at 4, and 0 FAIL.

### Fixed after the last round, not rescored (shots/r7, hc-top.png)
- **Arrowhead on "₹160":** the arrow now ends above the price, at the circle's upper edge.
- **Phone comparison cells:** both columns share the same label-then-value structure, aligned to the top.
- **High Contrast at scroll 0:** captured with forced-colors at 1440. The key, roadmap keys and mini-keys get a CanvasText border, the lamps keep their red (forced-color-adjust:none), and the caption card gets a border.
- **"Auto‑update":** uses a non-breaking hyphen. The roadmap grid uses minmax(0,1fr), so long words wrap inside their key (this was an l10n FAIL, now fixed).
- **Phone download key:** a 6 px ground-coloured outline masks the panel's hairline where they overlap.
- **Final checks:** scan 0 FAIL, matrix 0 FAIL, perf LCP 2.2 s and 239 KB.

### Left as is, with reasons
- **Line 12 at 3:** the critic never saw the hero in High Contrast. It's now verified in hc-top.png, but not rescored.
- **Line 15 at 3 (screenshot test):** the critic's next step was "the lamp lighting the card's top edge". That's a polish idea, not a defect.
- **Sora:** the reason is in DIRECTION.md (wide, geometric keycap-legend letterforms).
