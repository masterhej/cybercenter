# Experimental widget release gate

An unchanged wall is a regression requirement, not proof that the new
instrument belongs alongside the current flagship widgets.

1. **Compare against current peers.** Rebase the idea onto current main before
   wiring it. Compare screenshots and live behavior with relevant flagship
   channels at their normal presentation size, not with previous prototypes.
   Confirm existing channel ordering, help, picker, and default desk still work.
2. **Inspect real data.** Rehearse the user-facing keys and clicks in the actual
   app. Check the same entity or period in the footer, visual, and detail
   readout. If the view tours, make lock obvious and check manual stepping,
   freeze, and resume. Verify any alternate views or sorting actually change
   what the instrument displays. Animation must communicate something and
   never imply a data refresh, physical movement, or a real-time alert.
3. **Keep the GPU path native.** Share a single canvas for related surfaces;
   reuse existing native primitives and cache expensive invariant geometry.
   Test an animated frame pair and a repeat of the same frame; check resize,
   theme changes, and paused or locked behavior. Watch the established resource
   budgets instead of assuming a screenshot implies acceptable performance.
4. **Keep information on small terminals.** Test a real narrow or short
   viewport and a plain ASCII viewport. The selected item, units, and missing
   data state must survive; dropping an optional plot is fine.
5. **Prove the source.** Exercise the official product and a recorded fixture.
   Ground offline demos in labeled data (or mark simulation honestly). Distinguish
   prior observations, source validity, fetch time, and error states. State
   exactly what was verified if cloud HTTPS is limited.
6. **Deliver independently.** One experimental branch, an isolated config,
   no change to main. Compare preexisting Kitty and Unicode outputs in addition
   to examining the new rendering and exercising real controls.
