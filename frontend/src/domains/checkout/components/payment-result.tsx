import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { StatusTimeline, type TimelineStep } from "@/components/status-timeline";
import { Card } from "@/components/ui/card";

type PaymentResultProps = {
  icon: LucideIcon;
  /** Only when it adds something the heading doesn't say. */
  badge?: string;
  heading: string;
  body: string;
  orderLabel?: string;
  alert?: ReactNode;
  /** One solid button, at most one outline button beside it. */
  actions: ReactNode;
  /** Quiet text links under the buttons. */
  links: ReactNode;
  steps: TimelineStep[];
  note?: string;
};

/** Every page after payment: what happened, what to do, then what happens next. */
export function PaymentResult({ icon: Icon, badge, heading, body, orderLabel, alert, actions, links, steps, note }: PaymentResultProps) {
  return (
    <Card role="article" className="mx-auto max-w-xl divide-y divide-[var(--color-line)] p-0">
      <div className="p-5 pb-3 text-center lg:p-8 lg:pb-4">
        <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-full bg-[var(--color-green)] text-white">
          <Icon className="h-6 w-6" aria-hidden="true" />
        </div>
        {badge ? <p className="mt-4 text-sm font-semibold text-[var(--color-muted)]">{badge}</p> : null}
        <h1 className={`${badge ? "mt-1" : "mt-4"} text-balance font-display text-[2rem] leading-[1.2] text-[var(--color-ink)] lg:text-[2.4rem]`}>{heading}</h1>
        <p className="mt-3 text-sm leading-relaxed text-[var(--color-muted)]">{body}</p>
        {orderLabel ? <p className="mt-3 text-sm font-semibold text-[var(--color-ink)]">{orderLabel}</p> : null}
        {alert}
        <div className="mt-6 grid gap-2 lg:auto-cols-fr lg:grid-flow-col">{actions}</div>
        <div className="mt-2 flex flex-wrap justify-center gap-x-6">{links}</div>
      </div>
      <section className="p-5 lg:px-8 lg:py-6" aria-labelledby="payment-next">
        <h2 id="payment-next" className="text-base font-semibold text-[var(--color-ink)]">What happens next</h2>
        <StatusTimeline steps={steps} className="mt-4" />
        {note ? <p className="mt-2 text-sm leading-relaxed text-[var(--color-muted)]">{note}</p> : null}
      </section>
    </Card>
  );
}
