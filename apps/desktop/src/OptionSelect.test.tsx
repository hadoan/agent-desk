import { afterEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Field } from "./ui";
import { Permissions } from "./Permissions";
import { Engineering } from "./Engineering";
import { emptySnapshot, taskFixture, agentFixture } from "./fixtures";

afterEach(cleanup);
const ids = Array.from({ length: 2000 }, (_, i) => "item-" + i);

it("keeps an off-page selected ID in the submitted form and never submits a filter", async () => {
  const submit = vi.fn();
  const user = userEvent.setup();
  render(
    <form
      onSubmit={(event) => {
        event.preventDefault();
        submit(Object.fromEntries(new FormData(event.currentTarget)));
      }}
    >
      <Field
        name="agent"
        label="Agent"
        options={ids}
        value={ids[1999]}
        required
      />
      <button>Continue</button>
    </form>,
  );
  const picker = screen.getByRole("combobox");
  expect(screen.getAllByRole("option")).toHaveLength(50);
  expect(screen.getByDisplayValue("item-1999")).toBe(picker);
  const search = screen.getByRole("searchbox");
  await user.type(search, "item-1876{Enter}");
  expect(submit).not.toHaveBeenCalled();
  expect(screen.getByDisplayValue("item-1999")).toBe(picker);
  await user.selectOptions(picker, "item-1876");
  fireEvent.change(search, { target: { value: "nothing" } });
  expect(screen.getByText("No results")).toBeTruthy();
  expect(screen.getByDisplayValue("item-1876")).toBe(picker);
  await user.click(screen.getByText("Continue"));
  expect(submit).toHaveBeenCalledExactlyOnceWith({ agent: "item-1876" });
});
it("keeps small option sets native and switches to filtered choices without losing edits", async () => {
  const user = userEvent.setup();
  const setup = (options: string[]) => (
    <Field name="task" label="Task" options={options} />
  );
  const { rerender } = render(setup(ids.slice(0, 5)));
  expect(screen.queryByRole("searchbox")).toBeNull();
  await user.selectOptions(screen.getByLabelText("Task"), "item-1");
  rerender(setup([...ids].reverse()));
  expect(screen.getByDisplayValue("item-1")).toBeTruthy();
  const search = screen.getByRole("searchbox");
  fireEvent.change(search, { target: { value: "item-12" } });
  expect(screen.getByRole("option", { name: "item-12" })).toBeTruthy();
  expect(screen.getAllByRole("option").length).toBeLessThanOrEqual(51);
});
it("filters eligible Git tickets by title while keeping the selected task unchanged", async () => {
  const user = userEvent.setup();
  const s = emptySnapshot();
  s.agents = [agentFixture("editor")];
  s.tasks = ids.map((id) =>
    taskFixture(id, id === "item-1599" ? "Special title" : "Other", "editor"),
  );
  s.tasks.push({
    ...taskFixture("unclaimed", "Hidden", "editor"),
    status: "open",
  });
  render(<Engineering workspace="sample" save={vi.fn()} s={s} />);
  const picker = screen.getByLabelText("Task");
  expect(within(picker).getAllByRole("option")).toHaveLength(51);
  const search = screen.getByRole("searchbox");
  fireEvent.change(search, { target: { value: "special" } });
  await user.selectOptions(picker, "item-1599");
  fireEvent.change(search, { target: { value: "Hidden" } });
  expect(screen.getByDisplayValue(/Special title/)).toBe(picker);
  expect(screen.queryByText(/unclaimed/)).toBeNull();
});
it("pages restrictions and never silently retargets a permission if its selected agent disappears", async () => {
  const user = userEvent.setup();
  const save = vi.fn();
  const s = emptySnapshot();
  s.agents = ids.map(agentFixture);
  s.policy = {
    version: 3,
    mode: "manual",
    capabilities: ["Shared memory"],
    restrictions: ids.map((id) => ({
      scope: "agent",
      id,
      capability: "Shared memory",
    })),
  };
  const { rerender } = render(<Permissions s={s} save={save} />);
  expect(screen.getAllByText(/ · item-.* · /)).toHaveLength(50);
  fireEvent.click(screen.getByText("Next page"));
  expect(screen.getByText(/ · item-50 · /)).toBeTruthy();
  await user.selectOptions(screen.getByLabelText("Scope"), "agent");
  expect(screen.queryByRole("checkbox")).toBeNull();
  const search = screen.getByRole("searchbox");
  fireEvent.change(search, { target: { value: "item-1725" } });
  await user.selectOptions(screen.getByLabelText("ID"), "item-1725");
  fireEvent.change(search, { target: { value: "item-1434" } });
  await user.click(screen.getByRole("checkbox"));
  expect(save).toHaveBeenCalledExactlyOnceWith("permission", {
    scope: "agent",
    id: "item-1725",
    capability: "Shared memory",
    allow: "true",
    version: "3",
  });
  rerender(
    <Permissions s={{ ...s, agents: s.agents.slice(0, 10) }} save={save} />,
  );
  expect(screen.queryByRole("checkbox")).toBeNull();
});
