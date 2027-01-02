import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Checkbox } from "@/components/ui/checkbox";
import { SwitchRow } from "@/components/ui/switch";

function Demo() {
  const [festive, setFestive] = useState(false);
  const [blouse, setBlouse] = useState(false);
  return (
    <>
      <label><Checkbox checked={festive} onChange={(e) => setFestive(e.target.checked)} />Festive</label>
      <SwitchRow label="Blouse piece" checked={blouse} onChange={(e) => setBlouse(e.target.checked)} />
      <SwitchRow label="Locked" disabled defaultChecked={false} />
    </>
  );
}

it("toggles from the label and the keyboard, and respects disabled", async () => {
  const user = userEvent.setup();
  render(<Demo />);
  const checkbox = screen.getByRole("checkbox", { name: "Festive" });
  const toggle = screen.getByRole("switch", { name: "Blouse piece" });

  await user.click(screen.getByText("Festive"));
  expect(checkbox).toBeChecked();
  await user.click(screen.getByText("Blouse piece"));
  expect(toggle).toBeChecked();
  await user.keyboard(" ");
  expect(toggle).not.toBeChecked();

  await user.click(screen.getByText("Locked"));
  expect(screen.getByRole("switch", { name: "Locked" })).not.toBeChecked();
});
