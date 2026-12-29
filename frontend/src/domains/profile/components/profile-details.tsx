import type { Dispatch, FormEvent, SetStateAction } from "react";
import { PhoneNumberInput } from "@/components/phone-number-input";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ProfileSection } from "@/domains/profile/components/profile-section";
import { TextAction } from "@/domains/profile/components/text-action";
import type { ProfileFormState } from "@/domains/profile/types";

const labelClass = "mb-1 block text-xs text-[var(--color-muted)]";

type ProfileDetailsProps = {
  form: ProfileFormState;
  setForm: Dispatch<SetStateAction<ProfileFormState>>;
  canSave: boolean;
  saving: boolean;
  onSave: () => void;
  loginMethodLabel: string;
  canDownload: boolean;
  onDownload: () => void;
  onSignOut: () => void;
};

/** Personal details, then the few account actions. */
export function ProfileDetails({
  form,
  setForm,
  canSave,
  saving,
  onSave,
  loginMethodLabel,
  canDownload,
  onDownload,
  onSignOut,
}: ProfileDetailsProps) {
  const set = (field: keyof ProfileFormState, value: string) => setForm((current) => ({ ...current, [field]: value }));
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (canSave && !saving) onSave();
  };

  return (
    <ProfileSection title="Profile">
      <Card className="divide-y divide-[var(--color-line)] p-0">
        <form noValidate onSubmit={submit} className="p-4 lg:p-6">
          <div className="grid gap-4 lg:grid-cols-2">
            <div>
              <label htmlFor="profile-first-name" className={labelClass}>First name *</label>
              <Input id="profile-first-name" required maxLength={255} autoComplete="given-name" value={form.firstName} onChange={(event) => set("firstName", event.target.value)} />
            </div>
            <div>
              <label htmlFor="profile-last-name" className={labelClass}>Last name</label>
              <Input id="profile-last-name" maxLength={255} autoComplete="family-name" value={form.lastName} onChange={(event) => set("lastName", event.target.value)} />
            </div>
            <div>
              <label htmlFor="profile-mobile-number" className={labelClass}>Mobile number *</label>
              <PhoneNumberInput id="profile-mobile-number" value={form.phoneNumber} onChange={(event) => set("phoneNumber", event.target.value.replace(/[^0-9+()\s-]/g, "").slice(0, 20))} />
            </div>
            <div>
              <label htmlFor="profile-dob" className={labelClass}>Date of birth</label>
              <Input id="profile-dob" type="date" value={form.dateOfBirth} max={new Date().toISOString().slice(0, 10)} onChange={(event) => set("dateOfBirth", event.target.value)} />
            </div>
            <fieldset>
              <legend className={labelClass}>Gender</legend>
              <div className="flex flex-wrap gap-x-5">
                {(["male", "female", "other"] as const).map((option) => (
                  <label key={option} className="inline-flex min-h-11 cursor-pointer items-center gap-2 text-sm text-[var(--color-ink)]">
                    <input
                      type="radio"
                      name="profile-gender"
                      value={option}
                      checked={form.gender === option}
                      onChange={() => set("gender", option)}
                      className="h-4 w-4 accent-[var(--color-green)]"
                    />
                    <span className="capitalize">{option}</span>
                  </label>
                ))}
              </div>
            </fieldset>
          </div>
          <Button type="submit" disabled={!canSave || saving} className="mt-4 w-full lg:w-auto">
            {saving ? "Saving..." : "Save"}
          </Button>
        </form>

        <div className="p-4 pb-2 lg:px-6">
          <p className="text-sm text-[var(--color-muted)]">Signed in with {loginMethodLabel}.</p>
          <div className="flex flex-wrap gap-x-6">
            <TextAction onClick={onDownload} disabled={!canDownload}>Download my data</TextAction>
            {/* On desktop this is in the sidebar. */}
            <TextAction onClick={onSignOut} className="lg:hidden">Sign out</TextAction>
          </div>
        </div>
      </Card>
    </ProfileSection>
  );
}
