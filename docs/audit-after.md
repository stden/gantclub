**English** | [Eesti](et/audit-after.md) | [Русский](ru/audit-after.md)

# Final Technical Audit of GANT Club

Verification date: 9 December 2026. The table compares two isolated SvelteKit builds under identical measurement conditions. Production at `https://gantclub.ee/` was updated during final verification; public pages match the tested preview build in content, and their CSS, JavaScript, and image assets match byte-for-byte.

## What Changed

- The homepage keeps the original logo, palette, and photography while improving mobile headline wrapping, touch target sizes, and schedule accessibility. The native menu works without JavaScript.
- Static HTML is generated for 13 pages, including eight verified events, the topic-filterable schedule, full archive, about page, and contacts. Stable event URLs remain accessible after events end.
- Dates, localized copy, times, statuses, and ticket availability come from a single model with stable IDs in `Europe/Tallinn`. Tickets are purchased on Fienta. In active browsers, sales hide once an event starts and the archive updates after it ends.
- Pages carry unique titles and descriptions, canonical links, Open Graph, Twitter Cards, and favicon. JSON-LD for Website, Organization, BreadcrumbList, and Event is generated from project data. `robots.txt`, XML sitemap, and `llms.txt` build alongside the pages.
- Responsive WebP assets preserve the original photography while reducing transfer size. Image dimensions are explicit and two display font weights preload early.

## Lighthouse Comparison

Identical local Lighthouse 13.7.0 profiles in Chrome 159. Lab measurements reflect homepage load size.

| Metric | Mobile before | Mobile after | Desktop before | Desktop after |
| --- | ---: | ---: | ---: | ---: |
| Performance | 100 | 98 | 100 | 100 |
| Accessibility | 100 | 100 | 100 | 100 |
| Best Practices | 100 | 100 | 100 | 100 |
| SEO | 100 | 100 | 100 | 100 |
| FCP | 0.751 s | 1.374 s | 0.332 s | 0.367 s |
| LCP | 1.802 s | 2.179 s | 0.463 s | 0.502 s |
| TBT | 0 ms | 0 ms | 0 ms | 0 ms |
| CLS | 0.0215 | 0.0000 | 0.0021 | 0.0000 |
| Transferred | 290.2 KiB | 237.2 KiB | 290.2 KiB | 237.2 KiB |

Transfer size dropped by 18.3%. Layout shift dropped to zero in both profiles. LCP increased by 0.377 s on mobile and 0.039 s on desktop.

### Public HTTPS

After deployment, the baseline measurements were repeated on the live domain. Performance, Accessibility, Best Practices, and SEO all scored 100 in both profiles.

| Metric | Mobile before | Mobile after | Desktop before | Desktop after |
| --- | ---: | ---: | ---: | ---: |
| FCP | 0.901 s | 0.901 s | 0.241 s | 0.241 s |
| LCP | 1.501 s | 1.576 s | 0.346 s | 0.341 s |
| TBT | 5 ms | 0 ms | 0 ms | 0 ms |
| CLS | 0.0145 | 0.0000 | 0.0014 | 0.0016 |
| Transferred | 295.2 KiB | 246.5 KiB | 297.1 KiB | 248.5 KiB |

## Checks

- `npm run check` completed with zero errors or warnings; `npm test` passed all 15 tests. The isolated static build succeeded. `npm audit` reported no known vulnerabilities in the current dependency tree.
- Chromium verified widths `320`, `360`, `375`, `390`, `414`, `768`, `1024`, `1280`, `1440`, `1920`, and `2560 px`. Logs also cover keyboard mobile menu use, topic filtering, loading all 13 pages without JavaScript on mobile and desktop, spot-checking WebKit, 404 responses, and 29 links without errors.
- With the clock set to 22 December, all eight events appear in the archive and expired ticket links are hidden. Event times were verified independent of the host computer's time zone.
- Axe found zero automated WCAG A/AA violations across all 13 pages.
- Public HTTPS serves all 13 sitemap pages, serves `robots.txt` and `llms.txt`, redirects `www` to the apex domain with HTTP 308, and returns 404 for unknown events.

## Limitations

- Announcements for the relocation event listed conflicting addresses. The page shows the confirmed city and omits the venue field from Event JSON-LD. Without an exact venue, Google may not show this meeting in rich event results. A shared illustration is used for social cards; individual events need verified cover images.
- Fienta seat availability may change between schedule updates. Static HTML refreshes on rebuild; browser status updates follow the event start/end timestamps.
- In the final configuration, Caddy serves `robots.txt` and `sitemap.xml` from the build. HTTP 404 is returned directly, while error-page styling loads via JavaScript ([deployment guide](deployment.md)).

## Artifacts

Detailed Lighthouse reports (mobile and desktop runs for local build and HTTPS), before/after screenshots, browser check logs, and axe results were saved locally outside the Git repository.
