#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ValueKind {
    Switch,
    Number(f64, f64),
    Integer(i64, i64),
    Choice(&'static [&'static str]),
    Text,
    Color,
    List,
    Table,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    pub key: &'static str,
    pub kind: ValueKind,
    pub summary: &'static str,
    pub writable: bool,
}

impl Setting {
    pub const fn new(key: &'static str, kind: ValueKind, summary: &'static str) -> Setting {
        Setting {
            key,
            kind,
            summary,
            writable: true,
        }
    }

    pub const fn read_only(self) -> Setting {
        Setting {
            writable: false,
            ..self
        }
    }
}

impl ValueKind {
    pub fn accepts(&self, value: &toml::Value) -> bool {
        match (self, value) {
            (ValueKind::Switch, toml::Value::Boolean(_)) => true,
            (ValueKind::Number(low, high), toml::Value::Float(number)) => {
                (*low..=*high).contains(number)
            }
            (ValueKind::Number(low, high), toml::Value::Integer(number)) => {
                (*low..=*high).contains(&(*number as f64))
            }
            (ValueKind::Integer(low, high), toml::Value::Integer(number)) => {
                (*low..=*high).contains(number)
            }
            (ValueKind::Choice(choices), toml::Value::String(chosen)) => {
                choices.contains(&chosen.as_str())
            }
            (ValueKind::Text, toml::Value::String(_)) => true,
            (ValueKind::Color, toml::Value::Array(channels)) => {
                channels.len() == 3
                    && channels
                        .iter()
                        .all(|channel| ValueKind::Number(0.0, 1.0).accepts(channel))
            }
            (ValueKind::List, toml::Value::Array(_)) => true,
            (ValueKind::Table, toml::Value::Table(_)) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_accepted_only_with_its_kinds_type_and_inside_its_range_or_choices() {
        assert!(ValueKind::Number(0.0, 1.0).accepts(&toml::Value::Integer(1)));
        assert!(!ValueKind::Number(0.0, 1.0).accepts(&toml::Value::Float(1.5)));
        assert!(!ValueKind::Integer(0, 23).accepts(&toml::Value::Float(3.0)));
        assert!(ValueKind::Choice(&["light", "dark"]).accepts(&"dark".into()));
        assert!(!ValueKind::Choice(&["light", "dark"]).accepts(&"dim".into()));
        assert!(ValueKind::Color.accepts(&toml::Value::Array(vec![
            0.into(),
            0.5.into(),
            1.into()
        ])));
        assert!(!ValueKind::Color.accepts(&toml::Value::Array(vec![0.into(), 2.into(), 1.into()])));
        assert!(!ValueKind::Switch.accepts(&"true".into()));
    }
}
