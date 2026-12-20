import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useIntl } from "react-intl";
import { Combobox } from "@base-ui/react/combobox";
import { getTimeZones } from "@vvo/tzdb";
import { Check, Search } from "lucide-react";
import { Connections, type Account } from "./Connections";
import layout from "./WorkspaceSettings.module.css";
import {
  ArrowLeft,
  Plug,
  Settings2,
  UserRound,
  ChevronsUpDown,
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
function normalize(text: string) {
  return text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .replaceAll("_", " ")
    .replaceAll("−", "-")
    .toLocaleLowerCase()
    .trim();
}
function matchesZone(zone: { label: string; search: string }, query: string) {
  return normalize(query)
    .replace(/(?:gmt|utc)\s*(?=[+-]\d)/g, "")
    .split(/\s+/)
    .every((word) => {
      const offset = /^([+-])(\d{1,2})(?::?(\d{2}))?$/.exec(word);
      if (!offset) return zone.search.includes(word);
      return zone.label.startsWith(
        "GMT " +
          offset[1] +
          offset[2].padStart(2, "0") +
          ":" +
          (offset[3] ?? ""),
      );
    });
}
function LocalTime({ zone, id }: { zone: string; id: string }) {
  const intl = useIntl(),
    t = useText();
  const [now, tick] = useState(Date.now);
  useEffect(() => {
    const timer = window.setTimeout(
      () => tick(Date.now()),
      60000 - (Date.now() % 60000),
    );
    return () => window.clearTimeout(timer);
  }, [now]);
  return (
    <small id={id} className={styles.hint}>
      {t("account.local")} ·{" "}
      {intl.formatTime(now, { timeZone: zone, timeStyle: "short" })}
    </small>
  );
}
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
  const search = useRef<HTMLInputElement>(null);
  const zones = useMemo(() => {
    const date = new Date();
    const options = getTimeZones({
      includeUtc: true,
      includeGmtOffsets: true,
      locale: intl.locale,
      date,
    }).map((zone) => {
      const offset = zone.currentTimeFormat.split(" ")[0];
      const name = new Intl.DateTimeFormat(intl.locale, {
        timeZone: zone.name,
        timeZoneName: "long",
      })
        .formatToParts(date)
        .find((p) => p.type === "timeZoneName")?.value;
      const title =
        name && !/^(GMT|UTC)([+−-]|$)/.test(name) ? name : zone.alternativeName;
      const label =
        "GMT " +
        offset +
        (!title || /^(GMT|UTC)([+−-]|$)/.test(title) ? "" : " " + title);
      const places = zone.mainCities.filter(Boolean);
      const city = zone.name.split("/").at(-1)?.replaceAll("_", " ");
      if (places.length && city && !places.includes(city)) places.push(city);
      const cities = places.join(", ");
      return {
        id: zone.name,
        label,
        cities,
        aliases: zone.group,
        search: normalize(
          [
            zone.name,
            label,
            cities,
            zone.countryName,
            zone.currentAbbreviation,
            zone.alternativeName,
            ...zone.group,
          ].join(" "),
        ),
      };
    });
    if (!options.some((z) => z.id === timeZone || z.aliases.includes(timeZone)))
      options.push({
        id: timeZone,
        label: timeZone.replaceAll("_", " "),
        cities: "",
        aliases: [],
        search: normalize(timeZone),
      });
    return options;
  }, [intl.locale, timeZone]);
  const value =
    zones.find((z) => z.id === selected) ??
    zones.find((z) => z.aliases.includes(selected));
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
      <div ref={popupRoot} className={styles.field}>
        <label htmlFor={inputId}>{t("account.zone")}</label>
        <Combobox.Root<(typeof zones)[number]>
          items={zones}
          autoHighlight
          disabled={busy}
          value={value ?? null}
          onValueChange={(zone) => {
            if (zone && zone !== value)
              select(zone.aliases.includes(timeZone) ? timeZone : zone.id);
          }}
          itemToStringLabel={(zone) => zone.label}
          filter={matchesZone}
        >
          <Combobox.Trigger
            id={inputId}
            aria-describedby={inputId + "-time"}
            className={styles.trigger}
          >
            <span>{value?.label}</span>
            <ChevronsUpDown aria-hidden />
          </Combobox.Trigger>
          <Combobox.Portal container={popupRoot}>
            <Combobox.Positioner
              align="start"
              sideOffset={6}
              collisionPadding={10}
              className={styles.position}
            >
              <Combobox.Popup
                initialFocus={search}
                aria-label={t("account.zone")}
                className={styles.popup}
              >
                <div className={styles.search}>
                  <Search aria-hidden />
                  <Combobox.Input
                    ref={search}
                    aria-label={t("account.search")}
                    placeholder={t("account.search")}
                  />
                </div>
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
                      <span>
                        {zone.label}
                        {zone.cities && <small>{zone.cities}</small>}
                      </span>
                      <Combobox.ItemIndicator>
                        <Check />
                      </Combobox.ItemIndicator>
                    </Combobox.Item>
                  )}
                </Combobox.List>
              </Combobox.Popup>
            </Combobox.Positioner>
          </Combobox.Portal>
        </Combobox.Root>
        <LocalTime zone={selected} id={inputId + "-time"} />
      </div>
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
