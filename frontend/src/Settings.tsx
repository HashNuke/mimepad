import { useMemo, useState } from "react";
import { useIntl } from "react-intl";
import { Combobox } from "@base-ui/react/combobox";
import { getTimeZones } from "@vvo/tzdb";
import { Check, Clock3, Search } from "lucide-react";
import { Modal, Skeleton } from "./Controls";
import { useText } from "./i18n";
import styles from "./Settings.module.css";

export type Theme = "light" | "dark";
type Props = {
  theme?: Theme;
  timeZone: string;
  onSave: (zone: string, theme: Theme) => void;
  onClose: () => void;
  busy?: boolean;
  failed?: boolean;
};
export function Settings({
  theme = "light",
  timeZone,
  onSave,
  onClose,
  busy,
  failed,
}: Props) {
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
  return (
    <Modal title={t("account.settings")} onClose={onClose}>
      <form
        aria-busy={busy}
        onSubmit={(e) => {
          e.preventDefault();
          if (
            !busy &&
            (appearance !== theme || (value && selected !== timeZone))
          )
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
          inline
          open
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
          <div className={styles.field}>
            <Combobox.Label>{t("account.zone")}</Combobox.Label>
            <div className={styles.search}>
              <Search />
              <Combobox.Input
                placeholder={t("account.search")}
                onFocus={(e) => e.target.select()}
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
                  <Combobox.ItemIndicator>
                    <Check />
                  </Combobox.ItemIndicator>
                  <span>{zone.label}</span>
                  <small>{zone.offset}</small>
                </Combobox.Item>
              )}
            </Combobox.List>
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
              busy ||
              (appearance === theme && (!value || selected === timeZone))
            }
          >
            {t(busy ? "shared.saving" : "shared.save")}
          </button>
        </div>
      </form>
    </Modal>
  );
}
