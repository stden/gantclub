import { createContext } from 'svelte';

export const [getSiteClock, setSiteClock] = createContext<() => Date>();
