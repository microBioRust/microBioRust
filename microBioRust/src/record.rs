//! # Shared record types for sequence-annotation formats
//!
//! This module holds the format-independent data model that the parsers and
//! writers share
//!
//! ## Structure of a [`Record`]
//!
//! A [`Record`] represents one entry (or contig) and holds its identifier,
//! whole-record DNA `sequence`, `length`, `start`, `end` and `strand`, plus four
//! feature containers:
//!
//! | Field          | Builder type                  | Value type           | Holds                                             |
//! |----------------|-------------------------------|----------------------|---------------------------------------------------|
//! | `source_map`   | [`SourceAttributeBuilder`]    | [`SourceAttributes`] | Source/contig details: organism, strain, mol_type |
//! | `cds`          | [`FeatureAttributeBuilder`]   | [`FeatureAttributes`]| Coding features: gene, product, codon start, etc. |
//! | `seq_features` | [`SequenceAttributeBuilder`]  | [`SequenceAttributes`]| Gene (`ffn`) and protein (`faa`) sequences        |
//! | `nc_features`  | [`NonCodingAttributeBuilder`] | [`NonCodingAttributes`]| rRNA, tRNA, ncRNA, regulatory and similar features |
//!
//! Each builder wraps an [`AttributeBuilder`], as an ordered map from a key (a locus
//! tag, or the source name) to a struct of attributes. Eachh field of those
//! attribute structs is an `Option`, so a feature only carries the values that
//! were actually present in the input.
//!
//! ## Setters and getters
//!
//! Each builder has a `set_counter` method that selects the key (for example a
//! locus tag) that the following setters apply to. Setters are named
//! `set_<field>`, return `&mut Self` so they can be chained, and create the
//! entry for the current key if it does not exist yet. Getters are named
//! `get_<field>`, take the key as `&str` and return `Option<&T>`.
//!
//! ```rust
//! use microBioRust::record::{RangeValue, Record};
//!
//! let mut record = Record::new();
//! record.cds
//!     .set_counter("b3304".to_string())
//!     .set_start(RangeValue::Exact(1))
//!     .set_stop(RangeValue::Exact(354))
//!     .set_gene("rplR".to_string())
//!     .set_strand(-1);
//!
//! assert_eq!(record.cds.get_gene("b3304"), Some(&"rplR".to_string()));
//! assert_eq!(record.cds.get_strand("b3304"), Some(&-1));
//! assert!(record.cds.get_product("b3304").is_none());
//! ```
//!
//! ## Other types
//!
//! - [`RangeValue`] is an enum coordinate that is exact, or a partial bound such as
//!   `<` or `>` in a GenBank location.
//! - [`FeatureKind`] classifies a feature key (`gene`, `CDS`, `rRNA`, `tRNA`, ...).
//!   [`FeatureKind::from_key`] maps unknown keys to `MiscFeature`, and
//!   [`FeatureKind::is_non_coding`] separates non-coding from coding kinds.
//! - [`TranslTable`] is a validated NCBI translation table number (1 to 33),
//!   with constants for the standard (1) and bacterial (11) tables.
//! - [`RecordRead`] and [`Records`] allow any format-specific reader to be used as an
//!   iterator over records.
//!
//! ## Panics and process exits
//!
//! - Calling a `set_<field>` method before `set_counter` panics with
//!   `"Counter key not set"`.
//! - [`AttributeBuilder::add`], [`AttributeBuilder::insert`] and
//!   [`AttributeBuilder::validate_all`] print an error on a duplicate key
//!   or a failed validation
//!
//! ## Macros
//!
//! Macros`create_getters!` and `create_builder!` generate the getters and
//! setters for each separate attribute struct.

///Shared generic record types to reduce duplication between gbk and embl
///Minimal initial introduction: defines generic containers and builders that mirror the existing API where possible
use lazy_static::lazy_static;
use paste::paste;
use regex::Regex;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;
use std::fmt::Debug;

#[macro_export]
macro_rules! create_getters {
    ($struct_name:ident, $attributes:ident, $( $field:ident: $type:ty ),* ) => {
        impl $struct_name {
            $(
                paste! {
                    pub fn [<get_$field:snake>](&self, key: &str) -> Option<&$type> {
                        self.$attributes.attributes
                            .get(key)
                            .and_then(|attr| attr.$field.as_ref())
                    }
                }
            )*
        }
    };
}

#[macro_export]
macro_rules! create_builder {
    ($builder_name:ident, $attributes:ident, $struct_name:ident, $counter_name:ident, $( $field:ident: $type:ty ),* ) => {
        impl $builder_name {
            pub fn new() -> Self {
                $builder_name {
                    $attributes: AttributeBuilder::new(),
                    $counter_name: None,
                }
            }

            pub fn set_counter(&mut self, counter: String) -> &mut Self {
                self.$counter_name = Some(counter);
                self
            }

            $(
                paste! {
                    pub fn [<set_$field:snake>](&mut self, value: $type) -> &mut Self {
                        if let Some(counter) = &self.$counter_name.clone() {
                            self.$attributes.attributes
                                .entry(counter.to_string())
                                .or_default()
                                .$field = Some(value);
                        } else {
                            panic!("Counter key not set");
                        }
                        self
                    }
                }
            )*

            pub fn build(self) -> BTreeMap<String, $struct_name> {
                self.$attributes.build()
            }

            pub fn iter_sorted(&'_ self) -> std::collections::btree_map::Iter<'_, String, $struct_name> {
                self.$attributes.iter_sorted()
            }
        }
    };
}

//stores the details of the source features in genbank (contigs)
#[derive(Debug, Serialize, Clone, Default)]
pub struct SourceAttributes {
    pub start: Option<RangeValue>,
    pub stop: Option<RangeValue>,
    pub organism: Option<String>,
    pub mol_type: Option<String>,
    pub strain: Option<String>,
    pub culture_collection: Option<String>,
    pub type_material: Option<String>,
    pub db_xref: Option<String>,
}

#[derive(Clone, Serialize, Debug, Default)]
pub struct SourceAttributeBuilder {
    pub source_attributes: AttributeBuilder<String, SourceAttributes>,
    pub source_name: Option<String>,
}

#[derive(Clone, Serialize, Debug, Default)]
pub struct FeatureAttributeBuilder {
    pub attributes: AttributeBuilder<String, FeatureAttributes>,
    pub locus_tag: Option<String>,
}

#[derive(Clone, Serialize, Debug, Default)]
pub struct SequenceAttributeBuilder {
    pub seq_attributes: AttributeBuilder<String, SequenceAttributes>,
    pub locus_tag: Option<String>,
}
//macro for creating the getters
create_getters!(
    SourceAttributeBuilder,
    source_attributes,
    start: RangeValue,
    stop: RangeValue,
    organism: String,
    mol_type: String,
    strain: String,
    culture_collection: String,
    type_material: String,
    db_xref: String
);

create_builder!(
    SourceAttributeBuilder,
    source_attributes,
    SourceAttributes,
    source_name,
    start: RangeValue,
    stop: RangeValue,
    organism: String,
    mol_type: String,
    strain: String,
    culture_collection: String,
    type_material: String,
    db_xref: String
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct TranslTable(u8);
impl TranslTable {
    pub const STANDARD: Self = Self(1);
    pub const BACTERIAL: Self = Self(11);
    //check NCBI table for strict validation
    pub fn new(id: u8) -> Option<Self> {
        (1..=33).contains(&id).then_some(Self(id))
    }
    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Hash, Default)]
pub enum FeatureKind {
    Gene,
    Cds,
    Rrna,
    Trna,
    Tmrna,
    Ncrna,
    MiscRna,
    Regulatory,
    RepeatRegion,
    MobileElement,
    #[default]
    MiscFeature,
}
impl FeatureKind {
    pub fn from_key(key: &str) -> Self {
        match key {
            "gene" => Self::Gene,
            "CDS" => Self::Cds,
            "rRNA" => Self::Rrna,
            "tRNA" => Self::Trna,
            "tmRNA" => Self::Tmrna,
            "ncRNA" => Self::Ncrna,
            "misc_RNA" => Self::MiscRna,
            "regulatory" => Self::Regulatory,
            "repeat_region" => Self::RepeatRegion,
            "mobile_element" => Self::MobileElement,
            "misc_feature" => Self::MiscFeature,
            _ => Self::MiscFeature,
        }
    }
}
impl FeatureKind {
    pub fn is_non_coding(&self) -> bool {
        matches!(
            self,
            Self::Rrna
                | Self::Trna
                | Self::Tmrna
                | Self::Ncrna
                | Self::MiscRna
                | Self::Regulatory
                | Self::RepeatRegion
                | Self::MobileElement
                | Self::MiscFeature
        )
    }
}

///the feature key checks if line is a feature header, with five spaces, then a key
pub fn feature_key(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("     ")?;
    if rest.starts_with(' ') {
        return None;
    }
    rest.split_whitespace().next()
}

lazy_static! {
    /// Regex for parsing location coordinates (e.g., "1..1000")
    /// Used in source and feature coordinate extraction
    pub(crate) static ref LOCATION_REGEX: Regex = Regex::new(r"([0-9]+)[[:punct:]]+([0-9]+)")
        .expect("Failed to compile LOCATION_REGEX");

    /// Regex for a location segment that is a single base (e.g., "15" or "complement(15)")
    static ref SINGLE_BASE_REGEX: Regex = Regex::new(r"(?:^|[\s(<>])([0-9]+)[\s)]*$")
        .expect("Failed to compile SINGLE_BASE_REGEX");
}

///collects the (start, stop) of each segment of a feature location line, a single base has the same start and stop
pub(crate) fn location_segments(line: &str) -> Vec<(u32, u32)> {
    let number = |s: &str| -> u32 {
        s.parse()
            .expect("failed to match and parse numerical location")
    };
    let mut segments = Vec::new();
    // Split on commas first, so that "15,1..9" is not read as the range 15 to 1
    for part in line.split(',') {
        if let Some(base) = SINGLE_BASE_REGEX.captures(part)
            && !LOCATION_REGEX.is_match(part)
        {
            segments.push((number(&base[1]), number(&base[1])));
        }
        for range in LOCATION_REGEX.captures_iter(part) {
            segments.push((number(&range[1]), number(&range[2])));
        }
    }
    segments
}

///attributes for the noncoding features
#[derive(Debug, Serialize, Clone, Default)]
pub struct NonCodingAttributes {
    pub feature_type: Option<FeatureKind>,
    pub start: Option<RangeValue>,
    pub stop: Option<RangeValue>,
    pub product: Option<String>,
    pub strand: Option<i8>,
}

create_getters!(
    NonCodingAttributeBuilder,
    noncoding_attributes,
    feature_type: FeatureKind,
    start: RangeValue,
    stop: RangeValue,
    product: String,
    strand: i8
);

#[derive(Clone, Serialize, Debug, Default)]
pub struct NonCodingAttributeBuilder {
    pub noncoding_attributes: AttributeBuilder<String, NonCodingAttributes>,
    pub feature_id: Option<String>,
}

create_builder!(
    NonCodingAttributeBuilder,
    noncoding_attributes,
    NonCodingAttributes,
    feature_id,
    feature_type: FeatureKind,
    start: RangeValue,
    stop: RangeValue,
    product: String,
    strand: i8
);

///attributes for each feature, cds
#[derive(Debug, Serialize, Clone, Default)]
pub struct FeatureAttributes {
    pub feature_type: Option<FeatureKind>,
    pub start: Option<RangeValue>,
    pub stop: Option<RangeValue>,
    pub gene: Option<String>,
    pub product: Option<String>,
    pub codon_start: Option<u8>,
    pub transl_table: Option<TranslTable>,
    pub strand: Option<i8>, //   ec_number { value: String }
}

create_getters!(
    FeatureAttributeBuilder,
    attributes,
    feature_type: FeatureKind,
    start: RangeValue,
    stop: RangeValue,
    gene: String,
    product: String,
    codon_start: u8,
    transl_table: TranslTable,
    strand: i8
);

create_builder!(
    FeatureAttributeBuilder,
    attributes,
    FeatureAttributes,
    locus_tag,
    start: RangeValue,
    stop: RangeValue,
    gene: String,
    product: String,
    feature_type: FeatureKind,
    codon_start: u8,
    transl_table: TranslTable,
    strand: i8
);

///stores the sequences of the coding sequences (genes) and proteins. Also stores start, stop, codon_start and strand information
#[derive(Debug, Serialize, Clone, Default)]
pub struct SequenceAttributes {
    pub start: Option<RangeValue>,
    pub stop: Option<RangeValue>,
    pub sequence_ffn: Option<String>,
    pub sequence_faa: Option<String>,
    pub codon_start: Option<u8>,
    pub strand: Option<i8>,
}

create_getters!(
    SequenceAttributeBuilder,
    seq_attributes,
    start: RangeValue,
    stop: RangeValue,
    sequence_ffn: String,
    sequence_faa: String,
    codon_start: u8,
    strand: i8
);

create_builder!(
    SequenceAttributeBuilder,
    seq_attributes,
    SequenceAttributes,
    locus_tag,
    start: RangeValue,
    stop: RangeValue,
    sequence_ffn: String,
    sequence_faa: String,
    codon_start: u8,
    strand: i8
);

#[derive(Clone, Serialize, Debug, PartialEq, Eq, Hash)]
pub enum RangeValue {
    Exact(u32),
    LessThan(u32),
    GreaterThan(u32),
}
impl Default for RangeValue {
    fn default() -> Self {
        RangeValue::Exact(0)
    }
}

impl RangeValue {
    pub fn get_value(&self) -> u32 {
        match self {
            RangeValue::Exact(v) => *v,
            RangeValue::LessThan(v) => *v,
            RangeValue::GreaterThan(v) => *v,
        }
    }
}

///Traits to unify attribute enums across formats. Existing enums can implement Into these trait views if needed
pub trait HasStartStopStrand {
    fn start(&self) -> Option<RangeValue> {
        None
    }
    fn stop(&self) -> Option<RangeValue> {
        None
    }
    fn strand(&self) -> Option<i8> {
        None
    }
}

///Generic attribute builders
#[derive(Clone, Serialize, Debug)]
pub struct AttributeBuilder<K, V> {
    pub name: Option<String>,
    pub counter: Option<K>,
    pub attributes: BTreeMap<K, V>,
}
impl<K, V> Default for AttributeBuilder<K, V> {
    fn default() -> Self {
        Self {
            name: None,
            counter: None,
            attributes: BTreeMap::new(),
        }
    }
}

impl<K, V> AttributeBuilder<K, V>
where
    K: Eq + std::hash::Hash + Ord + Clone,
{
    pub fn iter_sorted(&self) -> std::collections::btree_map::Iter<'_, K, V> {
        self.attributes.iter()
    }
    pub fn iter(&self) -> std::collections::btree_map::Iter<'_, K, V> {
        self.attributes.iter()
    }
    pub fn iter_mut(&mut self) -> std::collections::btree_map::IterMut<'_, K, V> {
        self.attributes.iter_mut()
    }
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.attributes.keys()
    }
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.attributes.values()
    }
    pub fn is_empty(&self) -> bool {
        self.attributes.is_empty()
    }
    pub fn len(&self) -> usize {
        self.attributes.len()
    }
    pub fn contains_key(&self, key: &K) -> bool {
        self.attributes.contains_key(key)
    }
    pub fn get(&self, key: &K) -> Option<&V> {
        self.attributes.get(key)
    }
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.attributes.get_mut(key)
    }
    pub fn first_key_value(&self) -> Option<(&K, &V)> {
        self.attributes.iter().next()
    }
    pub fn build(self) -> BTreeMap<K, V> {
        self.attributes
    }
}

impl<K, V> AttributeBuilder<K, V>
where
    K: Eq + std::hash::Hash + Ord + Clone + Debug,
    V: Default + Debug,
{
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_counter(&mut self, key: K) -> &mut Self {
        self.counter = Some(key);
        self
    }
    pub fn set_name(&mut self, name: String) -> &mut Self {
        self.name = Some(name);
        self
    }
    pub fn get_name(&self) -> Option<&String> {
        self.name.as_ref()
    }
    pub fn entry_or_default(&mut self) -> &mut V {
        let key = self.counter.clone().expect("Counter key not set");
        self.attributes.entry(key).or_default()
    }
    pub fn add(&mut self, key: K, value: V) -> anyhow::Result<()> {
        if let Some(exists) = self.attributes.get(&key) {
            anyhow::bail!(
                "ERROR: Duplicate key detected: {:?} already exists.\n\
                 Existing value: {:?}\n\
                 Attempted duplicate: {:?}\n\
                 Halting parser, file is invalid, please fix duplicate",
                key,
                exists,
                value
            );
        }
        self.attributes.insert(key, value);
        Ok(())
    }
    pub fn insert(&mut self, value: V) -> anyhow::Result<()> {
        let key = self.counter.clone().expect("Counter key not set");
        self.add(key, value)
    }
    pub fn validate_all<F>(&self, source_file: &str, validator: F) -> anyhow::Result<()>
    where
        F: Fn(&K, &V) -> Option<String>,
    {
        let errors: Vec<String> = self
            .attributes
            .iter()
            .filter_map(|(key, value)| {
                validator(key, value).map(|msg| format!("key {:?}: {}", key, msg))
            })
            .collect();

        if !errors.is_empty() {
            anyhow::bail!(
                "{} validation errors in {}:\n{}",
                errors.len(),
                source_file,
                errors.join("\n")
            );
        }
        Ok(())
    }
}
impl<'a, K, V> IntoIterator for &'a AttributeBuilder<K, V>
where
    K: Ord + Eq + std::hash::Hash + Clone,
{
    type Item = (&'a K, &'a V);
    type IntoIter = std::collections::btree_map::Iter<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_sorted()
    }
}
impl<'a, K, V> IntoIterator for &'a mut AttributeBuilder<K, V>
where
    K: Ord + Eq + std::hash::Hash + Clone,
{
    type Item = (&'a K, &'a mut V);
    type IntoIter = std::collections::btree_map::IterMut<'a, K, V>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

///Generic record and records container
#[derive(Clone, Serialize, Debug)]
pub struct Record {
    pub id: String,
    pub sequence: String,
    pub length: u32,
    pub start: usize,
    pub end: usize,
    pub strand: i32,
    pub source_map: SourceAttributeBuilder,
    pub nc_features: NonCodingAttributeBuilder,
    pub cds: FeatureAttributeBuilder,
    pub seq_features: SequenceAttributeBuilder,
}

impl Record {
    /// Create a new instance.
    pub fn new() -> Self {
        Record {
            id: "".to_owned(),
            length: 0,
            sequence: "".to_owned(),
            start: 0,
            end: 0,
            strand: 0,
            source_map: SourceAttributeBuilder::new(),
            nc_features: NonCodingAttributeBuilder::new(),
            cds: FeatureAttributeBuilder::new(),
            seq_features: SequenceAttributeBuilder::new(),
        }
    }
    pub fn is_empty(&mut self) -> bool {
        self.id.is_empty() && self.length == 0
    }
    pub fn check(&mut self) -> Result<(), &str> {
        if self.id().is_empty() {
            return Err("Expecting id for Gbk record.");
        }
        Ok(())
    }
    pub fn id(&mut self) -> &str {
        &self.id
    }
    pub fn length(&mut self) -> u32 {
        self.length
    }
    pub fn sequence(&mut self) -> &str {
        &self.sequence
    }
    pub fn start(&mut self) -> u32 {
        self.start.try_into().unwrap()
    }
    pub fn end(&mut self) -> u32 {
        self.end.try_into().unwrap()
    }
    pub fn strand(&mut self) -> i32 {
        self.strand
    }
    pub fn cds(&mut self) -> FeatureAttributeBuilder {
        self.cds.clone()
    }
    pub fn source_map(&mut self) -> SourceAttributeBuilder {
        self.source_map.clone()
    }
    pub fn nc_features(&mut self) -> NonCodingAttributeBuilder {
        self.nc_features.clone()
    }
    pub fn seq_features(&mut self) -> SequenceAttributeBuilder {
        self.seq_features.clone()
    }
    pub(crate) fn rec_clear(&mut self) {
        self.id.clear();
        self.length = 0;
        self.sequence.clear();
        self.start = 0;
        self.end = 0;
        self.strand = 0;
        self.source_map = SourceAttributeBuilder::new();
        self.nc_features = NonCodingAttributeBuilder::new();
        self.cds = FeatureAttributeBuilder::new();
        self.seq_features = SequenceAttributeBuilder::new();
    }
}

impl Default for Record {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Record")
    }
}

/// Trait implemented by all format-specific readers.
/// Each format (GBK, EMBL, GFF) implements this to parse one Record at a time.
pub trait RecordRead {
    fn read(&mut self, record: &mut Record) -> Result<Record, anyhow::Error>;
}

/// Generic iterator over Records — works for any format that implements RecordRead.
/// Lives in record.rs because it is format-agnostic.
#[derive(Debug)]
pub struct Records<R: RecordRead> {
    reader: R,
    error_has_occurred: bool,
}

impl<R: RecordRead> Records<R> {
    pub fn new(reader: R) -> Self {
        Records {
            reader,
            error_has_occurred: false,
        }
    }
}

impl<R: RecordRead> Iterator for Records<R> {
    type Item = Result<Record, anyhow::Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.error_has_occurred {
            eprintln!("error was encountered in iteration");
            return None;
        }
        let mut record = Record::new();
        match self.reader.read(&mut record) {
            Ok(_) => {
                if record.is_empty() {
                    None
                } else {
                    Some(Ok(record))
                }
            }
            Err(e) => {
                self.error_has_occurred = true;
                Some(Err(anyhow::anyhow!("record read error: {:?}", e)))
            }
        }
    }
}
