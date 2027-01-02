"use client";

import { FormSkeleton } from "@/components/ui/skeleton";

import { Suspense, useEffect } from "react";
import Image from "next/image";
import { BRAND_LOGO_IMAGE } from "@/lib/brand-logo";
import { useSearchParams } from "next/navigation";
import { signIn } from "next-auth/react";
import { Button } from "@/components/ui/button";
import { Kicker, SectionHeading } from "@/components/ui/typography";
import { trackClientTelemetry } from "@/lib/client-telemetry";

function GoogleSignInButton({ label = "Sign in with Google" }: { label?: string }) {
  return (
    <Button
      size="lg"
      className="w-full"
      onClick={() => {
        trackClientTelemetry({
          route: "/imtheboss/login",
          userMode: "admin",
          action: "AUTH_SIGN_IN_GOOGLE_ATTEMPT",
          outcome: "success",
          errorClass: "none",
          errorCode: null,
          message: "Admin sign-in attempt initiated.",
          status: 200,
        });
        signIn("google", { callbackUrl: "/imtheboss" });
      }}
    >
      {label}
    </Button>
  );
}

function AdminLoginForm() {
  const searchParams = useSearchParams();
  const accessDenied = searchParams.get("error") === "AccessDenied";

  useEffect(() => {
    if (!accessDenied) return;
    trackClientTelemetry({
      route: "/imtheboss/login",
      userMode: "admin",
      action: "AUTH_SIGN_IN_GOOGLE",
      outcome: "failure",
      errorClass: "unauthorized",
      errorCode: "ACCESS_DENIED",
      message: "Admin access denied by backend role check.",
      status: 403,
    });
  }, [accessDenied]);

  return (
    <div className="flex min-h-dvh flex-col items-center justify-center gap-6 bg-[var(--color-green)] px-4 py-10">
      <Image
        {...BRAND_LOGO_IMAGE}
        alt="Sudatta's"
        className="h-12 w-auto max-w-full object-contain"
      />
      <section className="w-full max-w-md rounded-[var(--radius-panel)] border border-[var(--color-line)] bg-[var(--color-surface)] p-6 text-center sm:p-9 shadow-[var(--shadow-soft)]">
        <Kicker>Admin Access</Kicker>
        <SectionHeading size="default" className="mt-2">
          {accessDenied ? "Access denied" : "Sign in to continue"}
        </SectionHeading>
        <p className="mt-3 text-sm leading-relaxed text-[var(--color-muted)]">
          {accessDenied
            ? "This account doesn't have admin access yet."
            : "Use your Google account to open the Sudatta's admin panel."}
        </p>
        <div className="mt-7">
          <GoogleSignInButton label={accessDenied ? "Try another account" : "Sign in with Google"} />
        </div>
        <p className="mt-4 text-sm text-[var(--color-muted)]">
          You&apos;ll be taken to Google to sign in securely.
        </p>
      </section>
    </div>
  );
}

export default function AdminLoginPage() {
  return (
    <Suspense
      fallback={
        <div className="flex min-h-dvh items-center justify-center bg-[var(--color-green)]">
          <FormSkeleton label="Loading sign in" className="max-w-md px-6" />
        </div>
      }
    >
      <AdminLoginForm />
    </Suspense>
  );
}
