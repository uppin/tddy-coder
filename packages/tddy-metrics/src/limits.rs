use prometheus_client::encoding::text::encode;
use prometheus_client::metrics::family::Family;
use prometheus_client::metrics::gauge::Gauge;
use prometheus_client::registry::Registry;

fn limit_labels(reading: &tddy_limits::LimitReading) -> Vec<(String, String)> {
    let mut labels = vec![
        ("limit".to_string(), reading.name.clone()),
        ("kind".to_string(), reading.kind.as_str().to_string()),
    ];
    labels.extend(reading.labels.iter().cloned());
    labels
}

fn gauge_value(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

type LimitLabels = Vec<(String, String)>;

fn register_limit_family(
    registry: &mut Registry,
    name: &str,
    help: &str,
) -> Family<LimitLabels, Gauge> {
    let family = Family::<LimitLabels, Gauge>::default();
    registry.register(name, help, family.clone());
    family
}

struct LimitFamilies {
    capacity: Family<LimitLabels, Gauge>,
    depth: Family<LimitLabels, Gauge>,
    high_water: Family<LimitLabels, Gauge>,
    rejected: Family<LimitLabels, Gauge>,
    dropped: Family<LimitLabels, Gauge>,
}

impl LimitFamilies {
    fn register(registry: &mut Registry) -> Self {
        Self {
            capacity: register_limit_family(
                registry,
                "tddy_limit_capacity",
                "Capacity of a registered limit, when it has one.",
            ),
            depth: register_limit_family(
                registry,
                "tddy_limit_depth",
                "Current depth of a registered limit.",
            ),
            high_water: register_limit_family(
                registry,
                "tddy_limit_high_water",
                "Deepest depth seen for a registered limit.",
            ),
            rejected: register_limit_family(
                registry,
                "tddy_limit_rejected_total",
                "Work rejected because a registered limit was full.",
            ),
            dropped: register_limit_family(
                registry,
                "tddy_limit_dropped_total",
                "Accepted work later dropped for a registered limit.",
            ),
        }
    }

    fn record(&self, reading: &tddy_limits::LimitReading) {
        let labels = limit_labels(reading);
        if let Some(value) = reading.capacity {
            self.capacity.get_or_create(&labels).set(gauge_value(value));
        }
        self.depth
            .get_or_create(&labels)
            .set(gauge_value(reading.depth));
        self.high_water
            .get_or_create(&labels)
            .set(gauge_value(reading.high_water));
        self.rejected
            .get_or_create(&labels)
            .set(gauge_value(reading.rejected_total));
        self.dropped
            .get_or_create(&labels)
            .set(gauge_value(reading.dropped_total));
    }
}

pub(crate) fn encode_limits(readings: &[tddy_limits::LimitReading]) -> String {
    let mut registry = Registry::default();
    let families = LimitFamilies::register(&mut registry);
    for reading in readings {
        families.record(reading);
    }
    let mut buffer = String::new();
    encode(&mut buffer, &registry).expect("encoding limit metrics to a string cannot fail");
    buffer
}
