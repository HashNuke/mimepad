import { useId, useMemo, useRef, useState } from "react";
import { useIntl } from "react-intl";
import { Combobox } from "@base-ui/react/combobox";
import { getTimeZones } from "@vvo/tzdb";
import { Check, Clock3, Search } from "lucide-react";
import { Connections, type Account } from "./Connections";
import layout from "./WorkspaceSettings.module.css";
import {
  ArrowLeft,
  Plug,
  Settings2,
  UserRound,
  ChevronDown,
} from "lucide-react";
import { Brand, Modal, Skeleton } from "./Controls";
import { useText } from "./i18n";
import styles from "./Settings.module.css";

export type Theme = "light" | "dark";
type Props = {
  account?: Account;
  section?: "general" | "mcp";
  onSection?: (section: "general" | "mcp") => void;
  theme?: Theme;
  timeZone: string;
  onSave: (zone: string, theme: Theme) => void;
  onClose: () => void;
  busy?: boolean;
  failed?: boolean;
};
export function Settings({
  account,
  section = "general",
  onSection,
  theme = "light",
  timeZone,
  onSave,
  onClose,
  busy,
  failed,
}: Props) {
  const inputId = useId();
  const popupRoot = useRef<HTMLDivElement>(null);
  const [appearance, setAppearance] = useState(theme);
  const t = useText();
  const intl = useIntl();
  const [selected, select] = useState(timeZone);
  const zones = useMemo(
    () =>
      getTimeZones({ includeUtc: true, locale: intl.locale }).map((zone) => ({
        id: zone.name,
        label: zone.name.replaceAll("_", " "),
        offset: "GMT" + zone.currentTimeFormat.split(" ")[0],
        search: [
          zone.currentTimeFormat,
          zone.countryName,
          zone.currentAbbreviation,
          ...zone.group,
          ...zone.mainCities,
        ]
          .join(" ")
          .replaceAll("_", " ")
          .toLocaleLowerCase(intl.locale),
      })),
    [intl.locale],
  );
  const value = zones.find((z) => z.id === selected);
  const [tab, change] = useState(section);
  const form = (
    <form
      aria-busy={busy}
      onSubmit={(e) => {
        e.preventDefault();
        if (!busy && (appearance !== theme || (value && selected !== timeZone)))
          onSave(selected, appearance);
      }}
    >
      <div className={styles.preview}>
        <Clock3 />
        <div>
          <strong>{selected.replaceAll("_", " ")}</strong>
          <div>
            {t("account.local")} ·{" "}
            {intl.formatTime(new Date(), {
              timeZone: selected,
              timeStyle: "short",
            })}
          </div>
        </div>
      </div>
      <Combobox.Root
        openOnInputClick
        items={zones}
        disabled={busy}
        value={value ?? null}
        onValueChange={(zone) => {
          if (zone) select(zone.id);
        }}
        itemToStringLabel={(zone) => zone.label}
        filter={(zone, q) =>
          zone.search.includes(
            q
              .trim()
              .replaceAll("_", " ")
              .replace(/^GMT/i, "")
              .toLocaleLowerCase(intl.locale),
          )
        }
      >
        <div ref={popupRoot} className={styles.field}>
          <label htmlFor={inputId}>{t("account.zone")}</label>
          <div className={styles.search}>
            <Search />
            <Combobox.Input
              id={inputId}
              placeholder={t("account.search")}
              onFocus={(e) => e.target.select()}
            />
            <Combobox.Trigger
              aria-label={t("account.zone")}
              className={styles.toggle}
            >
              <ChevronDown />
            </Combobox.Trigger>
          </div>
          <Combobox.Portal container={popupRoot}>
            <Combobox.Positioner sideOffset={5} className={styles.position}>
              <Combobox.Popup className={styles.popup}>
                <Combobox.Empty className={styles.empty}>
                  {t("account.none")}
                </Combobox.Empty>
                <Combobox.List className={styles.list}>
                  {(zone) => (
                    <Combobox.Item
                      key={zone.id}
                      value={zone}
                      className={styles.zone}
                    >
                      <Combobox.ItemIndicator>
                        <Check />
                      </Combobox.ItemIndicator>
                      <span>{zone.label}</span>
                      <small>{zone.offset}</small>
                    </Combobox.Item>
                  )}
                </Combobox.List>
              </Combobox.Popup>
            </Combobox.Positioner>
          </Combobox.Portal>
        </div>
      </Combobox.Root>
      <label className={styles.appearance}>
        <input
          type="checkbox"
          checked={appearance === "dark"}
          disabled={busy}
          onChange={(e) => setAppearance(e.target.checked ? "dark" : "light")}
        />
        {t("account.dark")}
      </label>
      {failed && <span role="alert">{t("account.failed")}</span>}
      {busy && <Skeleton label={t("shared.saving")} />}
      <div className={styles.actions}>
        <button type="button" onClick={onClose}>
          {t("shared.cancel")}
        </button>
        <button
          className="primary"
          disabled={
            busy || (appearance === theme && (!value || selected === timeZone))
          }
        >
          {t(busy ? "shared.saving" : "shared.save")}
        </button>
      </div>
    </form>
  );
  if (!account)
    return (
      <Modal title={t("account.settings")} onClose={onClose}>
        {form}
      </Modal>
    );
  return (
    <div className={layout.layout}>
      <aside className={layout.rail}>
        <Brand />
        <button className={layout.back} onClick={onClose}>
          <ArrowLeft />
          {t("space.back")}
        </button>
        <div className={layout.identity}>
          <span>
            <UserRound />
          </span>
          <div>
            <strong>{account.username}</strong>
            <small>{t("mcp.account")}</small>
          </div>
        </div>
        <nav aria-label={t("mcp.account")}>
          {(["general", "mcp"] as const).map((key) => (
            <button
              key={key}
              aria-current={key === tab ? "page" : undefined}
              onClick={() => {
                change(key);
                onSection?.(key);
              }}
            >
              {key === "general" ? (
                <>
                  <Settings2 />
                  {t("space.general")}
                </>
              ) : (
                <>
                  <Plug />
                  MCP
                </>
              )}
            </button>
          ))}
        </nav>
      </aside>
      <main className={layout.main}>
        <header>
          <small>{t("mcp.account")}</small>
          <h1>{tab === "general" ? t("space.general") : "MCP"}</h1>
        </header>
        {tab === "general" ? form : <Connections account={account} />}
      </main>
    </div>
  );
}
