pub mod shortener;
mod tabular;

pub use tabular::{
    ColumnSizingConfigBuilder, RemovalPolicy, Row, Score, ScoreLevel, Shorten, ShortenResult,
    resize_columns,
};
