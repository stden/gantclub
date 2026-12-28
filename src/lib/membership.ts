export const clubPlan = { amount: 4500, currency: 'eur', interval: 'month', intervalCount: 12 } as const;

export const memberFields = {
  name: { label: 'Имя и фамилия', max: 120, required: true, autocomplete: 'name', type: 'text' },
  phone: { label: 'Телефон', max: 32, required: true, autocomplete: 'tel', type: 'tel' },
  telegram: { label: 'Ник в Telegram', max: 33, required: false, autocomplete: 'off', type: 'text' },
  email: { label: 'Email', max: 254, required: true, autocomplete: 'email', type: 'email' },
  occupation: { label: 'Сфера деятельности', max: 180, required: true, autocomplete: 'organization-title', type: 'text' },
  social: { label: 'Ссылка на социальные сети (Instagram, Facebook, LinkedIn)', max: 512, required: false, autocomplete: 'url', type: 'text' },
} as const;

export type MemberProfile = Record<keyof typeof memberFields, string>;
export type MemberRole = 'member' | 'admin';
export type Provider = 'google' | 'facebook' | 'telegram';
export interface DirectoryMember extends MemberProfile {
  role: MemberRole;
  verified: boolean;
  updatedAt: number;
  status: 'active' | 'expired' | null;
  periodEnd: number | null;
}
export interface MemberDirectoryPage {
  page: number;
  pages: number;
  total: number;
  billingSync: boolean;
  billingError: boolean;
  members: DirectoryMember[];
}
export interface MemberSession {
  providers: Provider[];
  emailEnabled: boolean;
  billingEnabled: boolean;
  billingError: boolean;
  billingSync: boolean;
  profile: MemberProfile | null;
  role?: MemberRole;
  provisional: boolean;
  pending: { provider: Provider; name: string; email: string } | null;
  codeSentTo: string;
  subscription: { status: 'active' | 'expired'; periodEnd: number; canRenew: boolean } | null;
}

export function fientaPaymentUrl(eventUrl: string, ticketId: number, email: string): string {
  const url = new URL(eventUrl);
  url.searchParams.set('ticket', String(ticketId));
  url.searchParams.set('step', email ? 'payment' : 'contacts');
  if (email) url.searchParams.set('email', email);
  return url.href;
}
