use std::cell::Cell;
use std::cmp::Ordering;

use mlua::{Function, Lua, Table, Value as LuaValue, Variadic};

use super::value::{Value, number_of};

const MAX_RANGE: i64 = 1_000_000;

pub(super) fn install(lua: &Lua, nodera: &Table) -> mlua::Result<()> {
    let list = lua.create_table()?;

    list.set(
        "slice",
        lua.create_function(
            |lua, (items, start, count): (Table, Option<i64>, Option<i64>)| {
                let all = read_list(&items)?;
                let from = start_index(start.unwrap_or(1), all.len());
                Ok(table_of(lua, window(&all, from, count))?)
            },
        )?,
    )?;
    list.set(
        "take",
        lua.create_function(|lua, (items, count): (Table, i64)| {
            let all = read_list(&items)?;
            Ok(table_of(lua, window(&all, 0, Some(count)))?)
        })?,
    )?;
    list.set(
        "drop",
        lua.create_function(|lua, (items, count): (Table, i64)| {
            let all = read_list(&items)?;
            let from = match count < 0 {
                true => start_index(count, all.len()),
                false => (count as usize).min(all.len()),
            };

            Ok(table_of(lua, all[from..].to_vec())?)
        })?,
    )?;
    list.set(
        "first",
        lua.create_function(|lua, (items, count): (Table, Option<i64>)| {
            let all = read_list(&items)?;

            match count {
                Some(count) => Ok(LuaValue::Table(table_of(lua, window(&all, 0, Some(count)))?)),
                None => Ok(all.first().cloned().unwrap_or(LuaValue::Nil)),
            }
        })?,
    )?;
    list.set(
        "last",
        lua.create_function(|lua, (items, count): (Table, Option<i64>)| {
            let all = read_list(&items)?;

            match count {
                Some(count) => {
                    let from = all.len().saturating_sub(count.max(0) as usize);
                    Ok(LuaValue::Table(table_of(
                        lua,
                        window(&all, from, Some(count)),
                    )?))
                }
                None => Ok(all.last().cloned().unwrap_or(LuaValue::Nil)),
            }
        })?,
    )?;
    list.set(
        "chunk",
        lua.create_function(|lua, (items, size): (Table, i64)| {
            let all = read_list(&items)?;
            let size = size.max(1) as usize;
            let chunks = lua.create_table()?;

            for (index, part) in all.chunks(size).enumerate() {
                chunks.set(index + 1, table_of(lua, part.to_vec())?)?;
            }

            Ok(chunks)
        })?,
    )?;
    list.set(
        "range",
        lua.create_function(|lua, (from, to, step): (i64, i64, Option<i64>)| {
            let step = step.unwrap_or(1);

            if step == 0 {
                return Err(mlua::Error::RuntimeError("step cannot be zero".to_owned()));
            }

            let table = lua.create_table()?;
            let mut value = from;
            let mut index = 1;

            while (step > 0 && value <= to) || (step < 0 && value >= to) {
                table.set(index, value)?;
                value += step;
                index += 1;

                if index > MAX_RANGE {
                    break;
                }
            }

            Ok(table)
        })?,
    )?;
    list.set(
        "fill",
        lua.create_function(|lua, (value, count): (LuaValue, i64)| {
            let table = lua.create_table()?;

            for index in 1..=count.max(0) {
                table.set(index, value.clone())?;
            }

            Ok(table)
        })?,
    )?;
    list.set(
        "concat",
        lua.create_function(|lua, tables: Variadic<Table>| {
            let mut all = Vec::new();

            for table in tables.iter() {
                all.extend(read_list(table)?);
            }

            table_of(lua, all)
        })?,
    )?;
    list.set(
        "join",
        lua.create_function(|_, (items, separator): (Table, Option<String>)| {
            let separator = separator.unwrap_or_default();
            let text = read_list(&items)?
                .iter()
                .map(|item| Value::from_lua(item).text())
                .collect::<Vec<_>>()
                .join(&separator);

            Ok(text)
        })?,
    )?;
    list.set(
        "split",
        lua.create_function(|lua, (text, separator): (String, Option<String>)| {
            let parts = match separator.as_deref().unwrap_or(",") {
                "" => text.chars().map(String::from).collect::<Vec<_>>(),
                separator => text.split(separator).map(str::to_owned).collect(),
            };

            texts(lua, &parts)
        })?,
    )?;
    list.set(
        "chars",
        lua.create_function(|lua, text: String| {
            texts(lua, &text.chars().map(String::from).collect::<Vec<_>>())
        })?,
    )?;
    list.set(
        "reverse",
        lua.create_function(|lua, items: Table| {
            let mut all = read_list(&items)?;
            all.reverse();
            table_of(lua, all)
        })?,
    )?;
    list.set(
        "copy",
        lua.create_function(|lua, items: Table| table_of(lua, read_list(&items)?))?,
    )?;
    list.set(
        "unique",
        lua.create_function(|lua, items: Table| {
            let mut seen: Vec<Value> = Vec::new();
            let mut all = Vec::new();

            for item in read_list(&items)? {
                let key = Value::from_lua(&item);

                if seen.contains(&key) {
                    continue;
                }

                seen.push(key);
                all.push(item);
            }

            table_of(lua, all)
        })?,
    )?;
    list.set(
        "flatten",
        lua.create_function(|lua, (items, depth): (Table, Option<u8>)| {
            let mut all = Vec::new();
            flatten(&read_list(&items)?, depth.unwrap_or(1), &mut all);
            table_of(lua, all)
        })?,
    )?;
    list.set(
        "zip",
        lua.create_function(|lua, tables: Variadic<Table>| {
            let sources: Vec<Vec<LuaValue>> = tables
                .iter()
                .map(read_list)
                .collect::<mlua::Result<Vec<_>>>()?;
            let rows = lua.create_table()?;
            let len = sources.iter().map(Vec::len).min().unwrap_or(0);

            for index in 0..len {
                let row = lua.create_table()?;

                for (column, source) in sources.iter().enumerate() {
                    row.set(column + 1, source[index].clone())?;
                }

                rows.set(index + 1, row)?;
            }

            Ok(rows)
        })?,
    )?;
    list.set(
        "sort",
        lua.create_function(|lua, (items, compare): (Table, Option<Function>)| {
            let mut all = read_list(&items)?;
            let failure = Cell::new(None);

            match compare {
                Some(compare) => all.sort_by(|a, b| {
                    match compare.call::<bool>((a.clone(), b.clone())) {
                        Ok(true) => Ordering::Less,
                        Ok(false) => Ordering::Greater,
                        Err(error) => {
                            failure.set(Some(error));
                            Ordering::Equal
                        }
                    }
                }),
                None => all.sort_by(default_order),
            }

            match failure.take() {
                Some(error) => Err(error),
                None => table_of(lua, all),
            }
        })?,
    )?;
    list.set(
        "map",
        lua.create_function(|lua, (items, function): (Table, Function)| {
            let mut mapped = Vec::new();

            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                mapped.push(function.call::<LuaValue>((item, index + 1))?);
            }

            table_of(lua, mapped)
        })?,
    )?;
    list.set(
        "filter",
        lua.create_function(|lua, (items, function): (Table, Function)| {
            let mut kept = Vec::new();

            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                if function.call::<bool>((item.clone(), index + 1))? {
                    kept.push(item);
                }
            }

            table_of(lua, kept)
        })?,
    )?;
    list.set(
        "reject",
        lua.create_function(|lua, (items, function): (Table, Function)| {
            let mut kept = Vec::new();

            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                if !function.call::<bool>((item.clone(), index + 1))? {
                    kept.push(item);
                }
            }

            table_of(lua, kept)
        })?,
    )?;
    list.set(
        "reduce",
        lua.create_function(
            |_, (items, function, initial): (Table, Function, Option<LuaValue>)| {
                let mut accumulator = initial.unwrap_or(LuaValue::Nil);

                for (index, item) in read_list(&items)?.into_iter().enumerate() {
                    accumulator = function.call::<LuaValue>((accumulator, item, index + 1))?;
                }

                Ok(accumulator)
            },
        )?,
    )?;
    list.set(
        "find",
        lua.create_function(|_, (items, function): (Table, Function)| {
            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                if function.call::<bool>((item.clone(), index + 1))? {
                    return Ok((item, LuaValue::Integer(index as i64 + 1)));
                }
            }

            Ok((LuaValue::Nil, LuaValue::Nil))
        })?,
    )?;
    list.set(
        "find_index",
        lua.create_function(|_, (items, function): (Table, Function)| {
            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                if function.call::<bool>((item.clone(), index + 1))? {
                    return Ok(LuaValue::Integer(index as i64 + 1));
                }
            }

            Ok(LuaValue::Nil)
        })?,
    )?;
    list.set(
        "index_of",
        lua.create_function(|_, (items, value): (Table, LuaValue)| {
            let needle = Value::from_lua(&value);

            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                if Value::from_lua(&item) == needle {
                    return Ok(LuaValue::Integer(index as i64 + 1));
                }
            }

            Ok(LuaValue::Nil)
        })?,
    )?;
    list.set(
        "contains",
        lua.create_function(|_, (items, value): (Table, LuaValue)| {
            let needle = Value::from_lua(&value);
            Ok(read_list(&items)?
                .iter()
                .any(|item| Value::from_lua(item) == needle))
        })?,
    )?;
    list.set(
        "count",
        lua.create_function(|_, items: Table| Ok(items.raw_len() as i64))?,
    )?;
    list.set(
        "count_if",
        lua.create_function(|_, (items, function): (Table, Function)| {
            let mut count = 0;

            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                if function.call::<bool>((item, index + 1))? {
                    count += 1;
                }
            }

            Ok(count)
        })?,
    )?;
    list.set(
        "every",
        lua.create_function(|_, (items, function): (Table, Function)| {
            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                if !function.call::<bool>((item, index + 1))? {
                    return Ok(false);
                }
            }

            Ok(true)
        })?,
    )?;
    list.set(
        "any",
        lua.create_function(|_, (items, function): (Table, Function)| {
            for (index, item) in read_list(&items)?.into_iter().enumerate() {
                if function.call::<bool>((item, index + 1))? {
                    return Ok(true);
                }
            }

            Ok(false)
        })?,
    )?;
    list.set(
        "sum",
        lua.create_function(|_, items: Table| {
            Ok(read_list(&items)?
                .iter()
                .filter_map(number_of)
                .sum::<f64>())
        })?,
    )?;
    list.set(
        "min",
        lua.create_function(|_, items: Table| Ok(extreme(&read_list(&items)?, Ordering::Less)))?,
    )?;
    list.set(
        "max",
        lua.create_function(|_, items: Table| Ok(extreme(&read_list(&items)?, Ordering::Greater)))?,
    )?;
    list.set(
        "average",
        lua.create_function(|_, items: Table| {
            let numbers: Vec<f64> = read_list(&items)?
                .iter()
                .filter_map(number_of)
                .collect();

            Ok(match numbers.is_empty() {
                true => LuaValue::Nil,
                false => LuaValue::Number(numbers.iter().sum::<f64>() / numbers.len() as f64),
            })
        })?,
    )?;
    list.set(
        "push",
        lua.create_function(|_, (items, value): (Table, LuaValue)| {
            items.raw_set(items.raw_len() + 1, value)?;
            Ok(items)
        })?,
    )?;
    list.set(
        "pop",
        lua.create_function(|_, items: Table| {
            let len = items.raw_len();

            if len == 0 {
                return Ok(LuaValue::Nil);
            }

            let value = items.raw_get::<LuaValue>(len)?;
            items.raw_set(len, LuaValue::Nil)?;
            Ok(value)
        })?,
    )?;
    list.set(
        "insert",
        lua.create_function(|_, (items, rest): (Table, Variadic<LuaValue>)| {
            match rest.len() {
                1 => {
                    items.raw_set(items.raw_len() + 1, rest[0].clone())?;
                }
                2 => {
                    let len = items.raw_len();
                    let index = rest[0]
                        .as_i64()
                        .ok_or_else(|| mlua::Error::RuntimeError("index must be a number".to_owned()))?
                        .clamp(1, len as i64 + 1) as usize;

                    for at in (index..=len).rev() {
                        items.raw_set(at + 1, items.raw_get::<LuaValue>(at)?)?;
                    }

                    items.raw_set(index, rest[1].clone())?;
                }
                _ => {
                    return Err(mlua::Error::RuntimeError(
                        "expected a value or an index and a value".to_owned(),
                    ));
                }
            }

            Ok(items)
        })?,
    )?;
    list.set(
        "remove",
        lua.create_function(|_, (items, index): (Table, i64)| {
            let len = items.raw_len();
            let at = start_index(index, len) + 1;

            if at > len {
                return Ok(LuaValue::Nil);
            }

            let value = items.raw_get::<LuaValue>(at)?;

            for shift in at..len {
                items.raw_set(shift, items.raw_get::<LuaValue>(shift + 1)?)?;
            }

            items.raw_set(len, LuaValue::Nil)?;
            Ok(value)
        })?,
    )?;
    list.set(
        "clear",
        lua.create_function(|_, items: Table| {
            for index in (1..=items.raw_len()).rev() {
                items.raw_set(index, LuaValue::Nil)?;
            }

            Ok(items)
        })?,
    )?;

    nodera.set("list", list)?;
    Ok(())
}

fn read_list(table: &Table) -> mlua::Result<Vec<LuaValue>> {
    table.clone().sequence_values::<LuaValue>().collect()
}

fn texts(lua: &Lua, parts: &[String]) -> mlua::Result<LuaValue> {
    let table = lua.create_table()?;

    for (index, part) in parts.iter().enumerate() {
        table.raw_set(index + 1, part.as_str())?;
    }

    Ok(LuaValue::Table(table))
}

fn table_of(lua: &Lua, items: Vec<LuaValue>) -> mlua::Result<Table> {
    let table = lua.create_table()?;

    for (index, item) in items.into_iter().enumerate() {
        table.raw_set(index + 1, item)?;
    }

    Ok(table)
}

fn start_index(start: i64, len: usize) -> usize {
    if start < 0 {
        (len as i64 + start).max(0) as usize
    } else {
        (start - 1).max(0) as usize
    }
}

fn window(all: &[LuaValue], from: usize, count: Option<i64>) -> Vec<LuaValue> {
    let len = all.len();
    let from = from.min(len);
    let to = match count {
        Some(count) if count >= 0 => (from + count as usize).min(len),
        Some(count) => (len as i64 + count).max(from as i64) as usize,
        None => len,
    };

    all[from..to.min(len)].to_vec()
}

fn flatten(source: &[LuaValue], depth: u8, out: &mut Vec<LuaValue>) {
    for item in source {
        match (depth, item) {
            (0, item) => out.push(item.clone()),
            (_, LuaValue::Table(table)) => {
                if let Ok(nested) = read_list(table) {
                    flatten(&nested, depth - 1, out);
                }
            }
            (_, item) => out.push(item.clone()),
        }
    }
}

fn default_order(a: &LuaValue, b: &LuaValue) -> Ordering {
    match (Value::from_lua(a), Value::from_lua(b)) {
        (Value::Number(a), Value::Number(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
        (Value::Text(a), Value::Text(b)) => a.cmp(&b),
        (a, b) => rank(&a).cmp(&rank(&b)),
    }
}

fn rank(value: &Value) -> u8 {
    match value {
        Value::Nil => 0,
        Value::Bool(_) => 1,
        Value::Number(_) => 2,
        Value::Text(_) => 3,
        Value::Bytes(_) => 4,
        Value::List(_) => 5,
    }
}

fn extreme(all: &[LuaValue], wanted: Ordering) -> LuaValue {
    let mut best: Option<&LuaValue> = None;

    for item in all {
        if number_of(item).is_none() {
            continue;
        }

        best = match best {
            Some(current) if default_order(current, item) == wanted => Some(current),
            _ => Some(item),
        };
    }

    best.cloned().unwrap_or(LuaValue::Nil)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Lua {
        let lua = Lua::new();
        let nodera = lua.create_table().expect("table");
        install(&lua, &nodera).expect("install");
        lua.globals().set("nodera", nodera).expect("globals");
        lua
    }

    fn eval(lua: &Lua, code: &str) -> String {
        lua.load(code).eval::<String>().expect("eval")
    }

    #[test]
    fn a_slice_takes_a_range_and_counts_from_the_end() {
        let lua = engine();

        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.slice({1,2,3,4,5}, 2, 2), '-')"
            ),
            "2-3"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.slice({1,2,3,4,5}, -2), '-')"
            ),
            "4-5"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.slice({1,2,3,4,5}, 2, -1), '-')"
            ),
            "2-3-4"
        );
        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.slice({1,2,3}, 9), '-')"),
            ""
        );
    }

    #[test]
    fn take_drop_first_and_last_agree_with_slice() {
        let lua = engine();

        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.take({1,2,3,4}, 2), '-')"
            ),
            "1-2"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.drop({1,2,3,4}, 2), '-')"
            ),
            "3-4"
        );
        assert_eq!(eval(&lua, "return tostring(nodera.list.first({7,8}))"), "7");
        assert_eq!(eval(&lua, "return tostring(nodera.list.last({7,8}))"), "8");
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.first({7,8,9}, 2), '-')"
            ),
            "7-8"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.last({7,8,9}, 2), '-')"
            ),
            "8-9"
        );
    }

    #[test]
    fn a_chunk_splits_into_fixed_size_groups() {
        let lua = engine();

        assert_eq!(
            eval(
                &lua,
                "local parts = nodera.list.chunk({1,2,3,4,5}, 2)\n\
                 return #parts .. ':' .. nodera.list.join(parts[3], '-')"
            ),
            "3:5"
        );
    }

    #[test]
    fn a_range_counts_up_and_down() {
        let lua = engine();

        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.range(1, 4), '-')"),
            "1-2-3-4"
        );
        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.range(5, 1, -2), '-')"),
            "5-3-1"
        );
        assert!(lua.load("return nodera.list.range(1, 2, 0)").eval::<Table>().is_err());
    }

    #[test]
    fn mapping_and_filtering_call_back_into_lua() {
        let lua = engine();

        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.map({1,2,3}, function(v) return v * 10 end), '-')"
            ),
            "10-20-30"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.filter({1,2,3,4}, function(v) return v % 2 == 0 end), '-')"
            ),
            "2-4"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.reject({1,2,3,4}, function(v) return v % 2 == 0 end), '-')"
            ),
            "1-3"
        );
        assert_eq!(
            eval(
                &lua,
                "return tostring(nodera.list.reduce({1,2,3}, function(acc, v) return acc + v end, 0))"
            ),
            "6"
        );
        assert_eq!(
            eval(
                &lua,
                "local item, index = nodera.list.find({1,2,3}, function(v) return v > 1 end)\n\
                 return tostring(item) .. '@' .. tostring(index)"
            ),
            "2@2"
        );
        assert_eq!(
            eval(&lua, "return tostring(nodera.list.find_index({4,5,6}, function(v) return v == 6 end))"),
            "3"
        );
        assert_eq!(
            eval(&lua, "return tostring(nodera.list.count_if({1,2,3,4}, function(v) return v > 2 end))"),
            "2"
        );
        assert_eq!(
            eval(&lua, "return tostring(nodera.list.every({2,4}, function(v) return v % 2 == 0 end))"),
            "true"
        );
        assert_eq!(
            eval(&lua, "return tostring(nodera.list.any({1,3}, function(v) return v % 2 == 0 end))"),
            "false"
        );
    }

    #[test]
    fn sorting_uses_numbers_first_and_accepts_a_comparator() {
        let lua = engine();

        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.sort({3,1,2}), '-')"),
            "1-2-3"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.sort({'b','a','c'}), '-')"
            ),
            "a-b-c"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.sort({1,2,3}, function(a, b) return a > b end), '-')"
            ),
            "3-2-1"
        );
        assert!(
            lua.load("return nodera.list.sort({1,2}, function() error('boom') end)")
                .eval::<Table>()
                .is_err()
        );
    }

    #[test]
    fn numbers_are_aggregated_and_searched() {
        let lua = engine();

        assert_eq!(eval(&lua, "return tostring(nodera.list.sum({1,2,3}))"), "6");
        assert_eq!(eval(&lua, "return tostring(nodera.list.min({3,1,2}))"), "1");
        assert_eq!(eval(&lua, "return tostring(nodera.list.max({3,1,2}))"), "3");
        assert_eq!(
            eval(&lua, "return tostring(nodera.list.average({1,2,3}))"),
            "2"
        );
        assert_eq!(
            eval(&lua, "return tostring(nodera.list.index_of({'a','b'}, 'b'))"),
            "2"
        );
        assert_eq!(
            eval(&lua, "return tostring(nodera.list.contains({'a','b'}, 'c'))"),
            "false"
        );
        assert_eq!(eval(&lua, "return tostring(nodera.list.count({1,2,3}))"), "3");
    }

    #[test]
    fn lists_are_joined_split_and_flattened() {
        let lua = engine();

        assert_eq!(eval(&lua, "return nodera.list.join({1,'a'}, ',')"), "1,a");
        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.split('a,b,c'), '|')"),
            "a|b|c"
        );
        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.chars('abc'), '-')"),
            "a-b-c"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.flatten({{1,2},{3}}), '-')"
            ),
            "1-2-3"
        );
        assert_eq!(
            eval(
                &lua,
                "return nodera.list.join(nodera.list.flatten({{1,{2}}}, 2), '-')"
            ),
            "1-2"
        );
        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.reverse({1,2}), '-')"),
            "2-1"
        );
        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.unique({1,1,2}), '-')"),
            "1-2"
        );
        assert_eq!(
            eval(
                &lua,
                "local rows = nodera.list.zip({1,2}, {'a','b'})\n\
                 return rows[2][1] .. rows[2][2]"
            ),
            "2b"
        );
        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.fill('x', 3), '')"),
            "xxx"
        );
        assert_eq!(
            eval(&lua, "return nodera.list.join(nodera.list.concat({1},{2,3}), '-')"),
            "1-2-3"
        );
    }

    #[test]
    fn a_list_is_edited_in_place() {
        let lua = engine();

        assert_eq!(
            eval(
                &lua,
                "local t = {1,2}\n\
                 nodera.list.push(t, 3)\n\
                 nodera.list.insert(t, 1, 0)\n\
                 local popped = nodera.list.pop(t)\n\
                 local removed = nodera.list.remove(t, 1)\n\
                 return nodera.list.join(t, '-') .. '|' .. tostring(popped) .. tostring(removed)"
            ),
            "1-2|30"
        );
        assert_eq!(
            eval(
                &lua,
                "local t = {1,2,3}\n\
                 nodera.list.clear(t)\n\
                 return tostring(#t)"
            ),
            "0"
        );
    }
}
