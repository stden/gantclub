import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { StepRegistry, runFeatureFile } from './gherkin.ts';
import { createDomHarness } from './svelte-dom.ts';
import { createAccountBddContext, registerAccountSteps, type AccountBddContext } from './steps/account.steps.ts';
import { createCatalogBddContext, registerCatalogSteps, type CatalogBddContext } from './steps/catalog.steps.ts';
import { registerEventsSteps, type EventsBddContext } from './steps/events.steps.ts';
import { createHolidayBddContext, registerHolidaySteps, type HolidayBddContext } from './steps/holiday.steps.ts';
import {
  createNavigationBddContext,
  registerNavigationSteps,
  type NavigationBddContext,
} from './steps/navigation.steps.ts';
import { registerVenuesSteps, type VenuesBddContext } from './steps/venues.steps.ts';

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

const holidayRegistry = new StepRegistry<HolidayBddContext>();
registerHolidaySteps(holidayRegistry);
runFeatureFile(
  path.join(REPO_ROOT, 'features', 'holiday_effects.feature'),
  async () => createHolidayBddContext(await createDomHarness()),
  holidayRegistry,
  (ctx) => {
    ctx.mountHandle?.unmount();
    ctx.harness.cleanup();
  },
);

const accountRegistry = new StepRegistry<AccountBddContext>();
registerAccountSteps(accountRegistry);
runFeatureFile(
  path.join(REPO_ROOT, 'features', 'member_account.feature'),
  async () => createAccountBddContext(await createDomHarness()),
  accountRegistry,
  (ctx) => {
    ctx.mountHandle?.unmount();
    ctx.harness.cleanup();
  },
);

const venuesRegistry = new StepRegistry<VenuesBddContext>();
registerVenuesSteps(venuesRegistry);
runFeatureFile(
  path.join(REPO_ROOT, 'features', 'venues_map.feature'),
  async () => ({ harness: await createDomHarness(), mountHandle: null }),
  venuesRegistry,
  (ctx) => {
    ctx.mountHandle?.unmount();
    ctx.harness.cleanup();
  },
);

const eventsRegistry = new StepRegistry<EventsBddContext>();
registerEventsSteps(eventsRegistry);
runFeatureFile(
  path.join(REPO_ROOT, 'features', 'events_and_archive.feature'),
  async () => ({ harness: await createDomHarness(), mountHandle: null }),
  eventsRegistry,
  (ctx) => {
    ctx.mountHandle?.unmount();
    ctx.harness.cleanup();
  },
);

const navigationRegistry = new StepRegistry<NavigationBddContext>();
registerNavigationSteps(navigationRegistry);
runFeatureFile(
  path.join(REPO_ROOT, 'features', 'navigation_i18n_and_content.feature'),
  async () => createNavigationBddContext(await createDomHarness()),
  navigationRegistry,
  (ctx) => {
    ctx.layoutHandle?.unmount();
    ctx.headerHandle?.unmount();
    ctx.harness.cleanup();
  },
);

const catalogRegistry = new StepRegistry<CatalogBddContext>();
registerCatalogSteps(catalogRegistry);
runFeatureFile(
  path.join(REPO_ROOT, 'features', 'feeds_and_catalog_domain.feature'),
  async () => createCatalogBddContext(),
  catalogRegistry,
);
