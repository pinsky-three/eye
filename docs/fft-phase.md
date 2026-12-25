# Reading the FFT phase graph

Choose **FFT phase**. Use **Compare** to select the asset to inspect and add or remove peers. In 3D, **View → Solo** isolates the inspected ribbon. Open **View** to choose the cycle period and window length. Open **Benchmark** in the toolbar to choose a reference. Leave **Benchmark** at **None** to follow the asset’s own cycle. Select a benchmark to see how the timing of two assets compares. Both modes keep the same calendar window as **Price**.

## What one point means

| View | Height at the inspected date | What to look at alongside it |
| --- | --- | --- |
| Price | Percentage change from the window’s opening close | **Close** gives the actual quote in its currency. |
| FFT phase, no benchmark | Angle of the fitted oscillation in the asset’s daily log returns | **Amplitude** gives the size of that component in log-return percent. A faint ribbon indicates a weak component relative to the variation in returns. |
| FFT phase, with benchmark | Asset phase minus benchmark phase at the chosen cycle length | **Coherence** ranges from 0 to 1. A stronger, more consistent relationship at this frequency gives a more opaque ribbon. |

For **PEN=X**, the quote is soles per US dollar. A lower closing price means one dollar buys fewer soles and the sol has strengthened. For example, the bundled closes fell from 3.701805 on June 15, 2022 to 3.681370 on June 16. One sol bought about 0.56% more dollars. An upward slope in the phase ribbon means the *angle* advanced. Check **Price** to answer which currency strengthened. [Source closes](../data/prices/PEN=X.csv)

## An eight-session toy market

Open the HTML file in a browser after cloning the repository. Move the session slider to read three plots together. [Interactive example](reading-a-phase-cycle.html)

One dollar starts at $P_0 = 3.80$ soles. Index the sessions from $t=1$. The daily log return averages 0.25% over each complete cycle, with an oscillation of amplitude 1 percentage point. Each session advances the cycle by 45°.

The **daily log return** in percent is

$$
r_t = 0.25 + 1.00 \cos\left(\frac{2\pi(t-1)}{8}\right).
$$

Applying that return gives the **closing price** in soles per dollar. Taking the logarithm recovers the return from two closes.

$$
P_t = P_{t-1} e^{r_t/100}, \qquad r_t = 100\ln(P_t/P_{t-1}).
$$

The graph wraps the **phase** onto an axis from −180° to +180°.

$$
\theta_t = 45^\circ(t-1), \qquad \phi_t = ((\theta_t+180^\circ)\bmod 360^\circ)-180^\circ.
$$

| Inspect these sessions | What to notice |
| --- | --- |
| 4 → 5 | The angle advances from +135° to the trough at −180°. The dial moves 45°. The graph jumps because +180° and −180° mark the same position. |
| 5 → 6 | Phase rises from −180° to −135° while the dollar falls from S/3.848 to S/3.830. The return is still negative. |
| 8 | Seven steps put the angle at 315°, displayed as −45°. The daily log return is **+0.96%**, and the close is **S/3.877**. |
| 1 and 9 | Both have phase 0° and return +1.25%. The prices are S/3.848 and S/3.926 because the returns accumulated between them. |

In this example 0° marks a crest in the **return component**. A complete tooth takes eight sessions because the toy contains an exact eight-session oscillation. For market data, Eye estimates how much of the chosen frequency is present and its phase as of each date.

## Sessions, windows and missing observations

A session is a date with an observed closing price. For a stock, Friday and the following Monday are usually consecutive sessions. Bitcoin counts weekend closes. In benchmark mode, Eye first matches the two series by closing date, then computes both returns between successive shared dates. Friday-to-Monday returns therefore cover the same dates in both series. The CSVs contain dates only, so differences in market closing times can affect the apparent lead.

The table uses the default **Window** of 3 cycles. For other settings, multiply the **Period** by the number of cycles for the standalone history, then multiply by four for a benchmark comparison.

| Period in sessions | Returns per standalone estimate | Matched returns per benchmark estimate |
| ---: | ---: | ---: |
| 3 | 9 | 36 |
| 8 | 24 | 96 |
| 16 (default) | 48 | 192 |
| 32 | 96 | 384 |
| 64 | 192 | 768 |
| 128 | 384 | 1,536 |
| 256 | 768 | 3,072 |
| 512 | 1,536 | 6,144 |
| 1,024 | 3,072 | 12,288 |

Each estimate needs one more close than the number of returns. A gap of more than seven calendar days restarts the window. Blank values can indicate insufficient history, a flat signal or an undefined angle. The 3-session setting can show standalone estimates for ANT’s short bundled history. **Observation** gives the sample date used by the inspector. The timeline controls which dates you see. Changing the cycle length changes the calculation.

In the bundled ten-year snapshot, BTC-USD has 3,651 daily returns, the longest equity histories have 2,513 and PEN=X has 2,601. A 1,024-session period needs 3,072 returns with a 3-cycle window, so only Bitcoin qualifies. Switching to 2 cycles reduces that requirement to 2,048 returns.

## Choosing how many cycles to use

Hold **Period** and **Inspect date** fixed, then change **Window**. Fewer cycles give recent changes more influence. More cycles help distinguish nearby frequencies and bring older observations into the estimate. Compare both the angle and the amplitude. For BTC-USD on 25 September 2023 with **Period** set to 512 sessions and **Benchmark** set to **None**, the bundled snapshot gives these readings.

| Window | Daily returns | Phase | Amplitude |
| ---: | ---: | ---: | ---: |
| 2 cycles | 1,024 | +165.6° | 0.357% |
| 3 cycles | 1,536 | +38.3° | 0.092% |
| 4 cycles | 2,048 | +34.4° | 0.244% |

The 3- and 4-cycle angles agree within 4° on that date. Shortening the window to 2 cycles moves the fitted wave close to its trough. This comparison measures sensitivity to history length. [Bitcoin closes](../data/prices/BTC-USD.csv)

FieldTrip’s time-frequency analysis tutorial uses a fixed number of cycles per frequency and demonstrates seven cycles with a sliding Hann window. AmiBroker’s trading-platform example lets analysts vary the FFT length in price bars and extract phase at a chosen frequency bin. In financial-cycle research, an ECB study addresses the same time-versus-frequency tradeoff with a Morlet wavelet, a different estimator. Eye’s range of 2–8 cycles is an exploration setting. [FieldTrip tutorial](https://www.fieldtriptoolbox.org/tutorial/sensor/timefrequencyanalysis/) · [AmiBroker FFT reference](https://www.amibroker.com/guide/afl/fft.html) · [ECB Occasional Paper 205, p. 60](https://www.ecb.europa.eu/pub/pdf/scpops/ecb.op205.en.pdf#page=61)

## Reading crossings and reversals in Bitcoin

Select **BTC-USD**, **View → 3D → Solo**, **Benchmark → None** and a **Window** of 3 cycles. With a **Period** of 512 sessions, the rising ribbon crosses 0° five times in the bundled snapshot. Each dot below marks the first daily close with a positive angle after a negative one. The vertical breaks at ±180° are where the angle wraps around at the trough.

![Bitcoin’s 512-session phase crosses zero on 11 March 2022, 17 August 2023, 5 July 2024, 17 September 2025 and 8 September 2026.](btc-512-zero-crossings.png)

On 17 August 2023, the phase went from −0.73° to +0.16° while the BTC closing price fell 7.10%. Zero degrees marks the crest of the fitted return component. The intervals between crossings were 524, 323, 439 and 356 days. Their spacing changes because Eye refits the component every day using the latest 1,536 returns.

Switch **Period** to **256 sessions** and inspect **25 Sep 2023**. Between 9 September and 13 October the phase moved backward, from +69.7° to −4.2°. The amplitude fell to 0.011% around the selected date. Contributions from different parts of the 768-return window nearly canceled, so a small change in their sum could move the angle substantially.

![The 256-session phase bends backward as amplitude falls. Setting September and October returns to zero leaves the phase curves nearly overlapping.](btc-256-phase-reversal.png)

The dashed line shows a sensitivity check using the same dates and weights with September and October returns set to zero. On 25 September that changed the angle from +36.54° to +36.61°. The bend persisted, supporting an explanation in terms of the older observations in the window. Attributing it to a specific market event would require independent evidence. [Bundled BTC closes](../data/prices/BTC-USD.csv)

## Comparing VOO with the dollar in Peru

Choose **VOO** as the asset, **PEN=X** as **Benchmark**, a **Window** of 3 cycles, and **Latest**. On December 4, 2026 the bundled snapshot gives the following readings.

| Cycle | VOO phase relative to PEN=X | Coherence | Equivalent offset within the cycle |
| ---: | ---: | ---: | ---: |
| 16 sessions | +151.4° | 0.62 | +6.7 shared sessions |
| 32 sessions | +119.2° | 0.36 | +10.6 shared sessions |

Positive angles put the asset ahead of the benchmark within the chosen oscillation. Near 0° the components crest together. Near ±180° a crest of one falls near a trough of the other. The 16-session result is close to opposition. The 32-session result has lower coherence, giving less support to a consistent timing relationship. These offsets describe historical alignment. Predictive use would require separate out-of-sample evidence.

To convert degrees to sessions, multiply the angle by the cycle length and divide by 360. Swapping asset and benchmark reverses the angle and preserves coherence. Comparing a signal with itself gives 0° and coherence 1 wherever the angle is defined. [VOO closes](../data/prices/VOO.csv) · [PEN=X closes](../data/prices/PEN=X.csv)

## How Eye calculates the estimates

For a chosen period of $T$ sessions and a window of $K$ cycles, Eye takes the latest $N=KT$ close-to-close log returns through the observation date. It removes their arithmetic mean and applies a periodic Hann window. The forward FFT bin at index $K$ represents exactly $K$ cycles in that window, so its frequency stays at $K/N=1/T$ as the history length changes. Eye then rotates the coefficient from the first sample to the last, so revisiting a date gives the same estimate at any zoom.

With returns $u_n=\ln(P_n/P_{n-1})$ in fractional units and sample indices $n=0,\ldots,N-1$ within the FFT window, the normalized complex coefficient is

$$
w_n=\tfrac12\left(1-\cos(2\pi n/N)\right),\qquad
z=\frac{2e^{-2\pi i/T}}{\sum_n w_n}
\sum_n w_n(u_n-\bar u)e^{-2\pi i n/T}.
$$

Standalone phase is the angle of $z$ in degrees. Amplitude in the inspector is $100|z|$. For comparison, Eye uses four consecutive, non-overlapping windows ending at the inspected date. With asset coefficients $A_j$ and benchmark coefficients $B_j$, it computes

$$
C=\sum_{j=1}^4 \overline{B_j}A_j,\qquad
\phi_{\rm relative}=\arg(C),\qquad
\mathrm{coherence}=\frac{|C|^2}{\left(\sum_j|B_j|^2\right)\left(\sum_j|A_j|^2\right)}.
$$

Averaging across windows lets changes in relative timing reduce coherence. The app caches the resulting dated series and ribbon meshes for the active settings. Panning, zooming and moving the inspector reuse them. [Rust implementation and synthetic-signal tests](../src/phase.rs) · [Cross-spectrum convention](https://docs.scipy.org/doc/scipy/reference/generated/scipy.signal.csd.html) · [Magnitude-squared coherence](https://docs.scipy.org/doc/scipy/reference/generated/scipy.signal.coherence.html)

## A full-history research example

Financial researchers have used cross-spectra to ask whether stock-market returns lead or lag one another at a particular frequency, and whether that relationship changes over time. Sampling prices at different times can also affect measured return relationships. [Knif, Pynnönen and Luoma on Finnish and Swedish markets](https://doi.org/10.1016/0377-2217(93)E0321-N) · [Lo and MacKinlay on nonsynchronous trading](https://www.nber.org/papers/w2960)

![Phase difference with pointwise uncertainty intervals and magnitude-squared coherence for NVDA relative to VOO across cycle lengths of 4 to 16 sessions](nvda-voo-fft-phase.png)

This figure uses the last 2,496 matched NVDA and VOO daily returns in the snapshot. It averages 39 non-overlapping, Hann-tapered 64-session blocks. At 16 sessions, NVDA’s phase relative to VOO was +7.3° and coherence was 0.53. Resampling paired blocks 6,000 times gave an approximate 95% pointwise phase interval of −3.4° to +19.6°. Its inclusion of zero leaves the lead unresolved. The figure summarizes the full sample at several frequencies. The interactive viewer instead follows one chosen frequency through time using trailing windows.
