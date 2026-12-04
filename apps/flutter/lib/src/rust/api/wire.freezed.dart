// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'wire.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$Intent {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Intent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Intent()';
}


}

/// @nodoc
class $IntentCopyWith<$Res>  {
$IntentCopyWith(Intent _, $Res Function(Intent) __);
}


/// Adds pattern-matching-related methods to [Intent].
extension IntentPatterns on Intent {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( Intent_OpenFolder value)?  openFolder,TResult Function( Intent_SelectRoot value)?  selectRoot,TResult Function( Intent_CloseRoot value)?  closeRoot,TResult Function( Intent_ToggleFolder value)?  toggleFolder,TResult Function( Intent_ShowRows value)?  showRows,TResult Function( Intent_PickTrack value)?  pickTrack,required TResult orElse(),}){
final _that = this;
switch (_that) {
case Intent_OpenFolder() when openFolder != null:
return openFolder(_that);case Intent_SelectRoot() when selectRoot != null:
return selectRoot(_that);case Intent_CloseRoot() when closeRoot != null:
return closeRoot(_that);case Intent_ToggleFolder() when toggleFolder != null:
return toggleFolder(_that);case Intent_ShowRows() when showRows != null:
return showRows(_that);case Intent_PickTrack() when pickTrack != null:
return pickTrack(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( Intent_OpenFolder value)  openFolder,required TResult Function( Intent_SelectRoot value)  selectRoot,required TResult Function( Intent_CloseRoot value)  closeRoot,required TResult Function( Intent_ToggleFolder value)  toggleFolder,required TResult Function( Intent_ShowRows value)  showRows,required TResult Function( Intent_PickTrack value)  pickTrack,}){
final _that = this;
switch (_that) {
case Intent_OpenFolder():
return openFolder(_that);case Intent_SelectRoot():
return selectRoot(_that);case Intent_CloseRoot():
return closeRoot(_that);case Intent_ToggleFolder():
return toggleFolder(_that);case Intent_ShowRows():
return showRows(_that);case Intent_PickTrack():
return pickTrack(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( Intent_OpenFolder value)?  openFolder,TResult? Function( Intent_SelectRoot value)?  selectRoot,TResult? Function( Intent_CloseRoot value)?  closeRoot,TResult? Function( Intent_ToggleFolder value)?  toggleFolder,TResult? Function( Intent_ShowRows value)?  showRows,TResult? Function( Intent_PickTrack value)?  pickTrack,}){
final _that = this;
switch (_that) {
case Intent_OpenFolder() when openFolder != null:
return openFolder(_that);case Intent_SelectRoot() when selectRoot != null:
return selectRoot(_that);case Intent_CloseRoot() when closeRoot != null:
return closeRoot(_that);case Intent_ToggleFolder() when toggleFolder != null:
return toggleFolder(_that);case Intent_ShowRows() when showRows != null:
return showRows(_that);case Intent_PickTrack() when pickTrack != null:
return pickTrack(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function()?  openFolder,TResult Function( String root)?  selectRoot,TResult Function( String root)?  closeRoot,TResult Function( String path)?  toggleFolder,TResult Function( int start,  int count)?  showRows,TResult Function( String track)?  pickTrack,required TResult orElse(),}) {final _that = this;
switch (_that) {
case Intent_OpenFolder() when openFolder != null:
return openFolder();case Intent_SelectRoot() when selectRoot != null:
return selectRoot(_that.root);case Intent_CloseRoot() when closeRoot != null:
return closeRoot(_that.root);case Intent_ToggleFolder() when toggleFolder != null:
return toggleFolder(_that.path);case Intent_ShowRows() when showRows != null:
return showRows(_that.start,_that.count);case Intent_PickTrack() when pickTrack != null:
return pickTrack(_that.track);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function()  openFolder,required TResult Function( String root)  selectRoot,required TResult Function( String root)  closeRoot,required TResult Function( String path)  toggleFolder,required TResult Function( int start,  int count)  showRows,required TResult Function( String track)  pickTrack,}) {final _that = this;
switch (_that) {
case Intent_OpenFolder():
return openFolder();case Intent_SelectRoot():
return selectRoot(_that.root);case Intent_CloseRoot():
return closeRoot(_that.root);case Intent_ToggleFolder():
return toggleFolder(_that.path);case Intent_ShowRows():
return showRows(_that.start,_that.count);case Intent_PickTrack():
return pickTrack(_that.track);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function()?  openFolder,TResult? Function( String root)?  selectRoot,TResult? Function( String root)?  closeRoot,TResult? Function( String path)?  toggleFolder,TResult? Function( int start,  int count)?  showRows,TResult? Function( String track)?  pickTrack,}) {final _that = this;
switch (_that) {
case Intent_OpenFolder() when openFolder != null:
return openFolder();case Intent_SelectRoot() when selectRoot != null:
return selectRoot(_that.root);case Intent_CloseRoot() when closeRoot != null:
return closeRoot(_that.root);case Intent_ToggleFolder() when toggleFolder != null:
return toggleFolder(_that.path);case Intent_ShowRows() when showRows != null:
return showRows(_that.start,_that.count);case Intent_PickTrack() when pickTrack != null:
return pickTrack(_that.track);case _:
  return null;

}
}

}

/// @nodoc


class Intent_OpenFolder extends Intent {
  const Intent_OpenFolder(): super._();
  






@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Intent_OpenFolder);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'Intent.openFolder()';
}


}




/// @nodoc


class Intent_SelectRoot extends Intent {
  const Intent_SelectRoot({required this.root}): super._();
  

/// The tab's root (`Tab::id`).
 final  String root;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Intent_SelectRootCopyWith<Intent_SelectRoot> get copyWith => _$Intent_SelectRootCopyWithImpl<Intent_SelectRoot>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Intent_SelectRoot&&(identical(other.root, root) || other.root == root));
}


@override
int get hashCode {
    return Object.hash(runtimeType,root);
}

@override
String toString() {
    return 'Intent.selectRoot(root: $root)';
}


}

/// @nodoc
abstract mixin class $Intent_SelectRootCopyWith<$Res> implements $IntentCopyWith<$Res> {
  factory $Intent_SelectRootCopyWith(Intent_SelectRoot value, $Res Function(Intent_SelectRoot) _then) = _$Intent_SelectRootCopyWithImpl;
@useResult
$Res call({
 String root
});




}
/// @nodoc
class _$Intent_SelectRootCopyWithImpl<$Res>
    implements $Intent_SelectRootCopyWith<$Res> {
  _$Intent_SelectRootCopyWithImpl(this._self, this._then);

  final Intent_SelectRoot _self;
  final $Res Function(Intent_SelectRoot) _then;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? root = null,}) {
  return _then(Intent_SelectRoot(
root: null == root ? _self.root : root // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Intent_CloseRoot extends Intent {
  const Intent_CloseRoot({required this.root}): super._();
  

/// The tab's root (`Tab::id`).
 final  String root;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Intent_CloseRootCopyWith<Intent_CloseRoot> get copyWith => _$Intent_CloseRootCopyWithImpl<Intent_CloseRoot>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Intent_CloseRoot&&(identical(other.root, root) || other.root == root));
}


@override
int get hashCode {
    return Object.hash(runtimeType,root);
}

@override
String toString() {
    return 'Intent.closeRoot(root: $root)';
}


}

/// @nodoc
abstract mixin class $Intent_CloseRootCopyWith<$Res> implements $IntentCopyWith<$Res> {
  factory $Intent_CloseRootCopyWith(Intent_CloseRoot value, $Res Function(Intent_CloseRoot) _then) = _$Intent_CloseRootCopyWithImpl;
@useResult
$Res call({
 String root
});




}
/// @nodoc
class _$Intent_CloseRootCopyWithImpl<$Res>
    implements $Intent_CloseRootCopyWith<$Res> {
  _$Intent_CloseRootCopyWithImpl(this._self, this._then);

  final Intent_CloseRoot _self;
  final $Res Function(Intent_CloseRoot) _then;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? root = null,}) {
  return _then(Intent_CloseRoot(
root: null == root ? _self.root : root // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Intent_ToggleFolder extends Intent {
  const Intent_ToggleFolder({required this.path}): super._();
  

/// The folder's path in the root (`Row::folder`).
 final  String path;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Intent_ToggleFolderCopyWith<Intent_ToggleFolder> get copyWith => _$Intent_ToggleFolderCopyWithImpl<Intent_ToggleFolder>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Intent_ToggleFolder&&(identical(other.path, path) || other.path == path));
}


@override
int get hashCode {
    return Object.hash(runtimeType,path);
}

@override
String toString() {
    return 'Intent.toggleFolder(path: $path)';
}


}

/// @nodoc
abstract mixin class $Intent_ToggleFolderCopyWith<$Res> implements $IntentCopyWith<$Res> {
  factory $Intent_ToggleFolderCopyWith(Intent_ToggleFolder value, $Res Function(Intent_ToggleFolder) _then) = _$Intent_ToggleFolderCopyWithImpl;
@useResult
$Res call({
 String path
});




}
/// @nodoc
class _$Intent_ToggleFolderCopyWithImpl<$Res>
    implements $Intent_ToggleFolderCopyWith<$Res> {
  _$Intent_ToggleFolderCopyWithImpl(this._self, this._then);

  final Intent_ToggleFolder _self;
  final $Res Function(Intent_ToggleFolder) _then;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? path = null,}) {
  return _then(Intent_ToggleFolder(
path: null == path ? _self.path : path // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class Intent_ShowRows extends Intent {
  const Intent_ShowRows({required this.start, required this.count}): super._();
  

/// The first row shown.
 final  int start;
/// How many rows fit.
 final  int count;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Intent_ShowRowsCopyWith<Intent_ShowRows> get copyWith => _$Intent_ShowRowsCopyWithImpl<Intent_ShowRows>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Intent_ShowRows&&(identical(other.start, start) || other.start == start)&&(identical(other.count, count) || other.count == count));
}


@override
int get hashCode {
    return Object.hash(runtimeType,start,count);
}

@override
String toString() {
    return 'Intent.showRows(start: $start, count: $count)';
}


}

/// @nodoc
abstract mixin class $Intent_ShowRowsCopyWith<$Res> implements $IntentCopyWith<$Res> {
  factory $Intent_ShowRowsCopyWith(Intent_ShowRows value, $Res Function(Intent_ShowRows) _then) = _$Intent_ShowRowsCopyWithImpl;
@useResult
$Res call({
 int start, int count
});




}
/// @nodoc
class _$Intent_ShowRowsCopyWithImpl<$Res>
    implements $Intent_ShowRowsCopyWith<$Res> {
  _$Intent_ShowRowsCopyWithImpl(this._self, this._then);

  final Intent_ShowRows _self;
  final $Res Function(Intent_ShowRows) _then;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? start = null,Object? count = null,}) {
  return _then(Intent_ShowRows(
start: null == start ? _self.start : start // ignore: cast_nullable_to_non_nullable
as int,count: null == count ? _self.count : count // ignore: cast_nullable_to_non_nullable
as int,
  ));
}


}

/// @nodoc


class Intent_PickTrack extends Intent {
  const Intent_PickTrack({required this.track}): super._();
  

/// The track (`Row::track`).
 final  String track;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Intent_PickTrackCopyWith<Intent_PickTrack> get copyWith => _$Intent_PickTrackCopyWithImpl<Intent_PickTrack>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Intent_PickTrack&&(identical(other.track, track) || other.track == track));
}


@override
int get hashCode {
    return Object.hash(runtimeType,track);
}

@override
String toString() {
    return 'Intent.pickTrack(track: $track)';
}


}

/// @nodoc
abstract mixin class $Intent_PickTrackCopyWith<$Res> implements $IntentCopyWith<$Res> {
  factory $Intent_PickTrackCopyWith(Intent_PickTrack value, $Res Function(Intent_PickTrack) _then) = _$Intent_PickTrackCopyWithImpl;
@useResult
$Res call({
 String track
});




}
/// @nodoc
class _$Intent_PickTrackCopyWithImpl<$Res>
    implements $Intent_PickTrackCopyWith<$Res> {
  _$Intent_PickTrackCopyWithImpl(this._self, this._then);

  final Intent_PickTrack _self;
  final $Res Function(Intent_PickTrack) _then;

/// Create a copy of Intent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? track = null,}) {
  return _then(Intent_PickTrack(
track: null == track ? _self.track : track // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc
mixin _$Patch {

 Object? get field0;



@override
bool operator ==(Object other) {
  final _this = this as Patch;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is Patch&&const DeepCollectionEquality().equals(other.field0, _this.field0));
}


@override
int get hashCode {
  final _this = this as Patch;
  return Object.hash(runtimeType,const DeepCollectionEquality().hash(_this.field0));
}

@override
String toString() {
  final _this = this as Patch;
  return 'Patch(field0: ${_this.field0})';
}


}

/// @nodoc
class $PatchCopyWith<$Res>  {
$PatchCopyWith(Patch _, $Res Function(Patch) __);
}


/// Adds pattern-matching-related methods to [Patch].
extension PatchPatterns on Patch {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( Patch_Tabs value)?  tabs,TResult Function( Patch_Rows value)?  rows,TResult Function( Patch_Details value)?  details,TResult Function( Patch_Notice value)?  notice,required TResult orElse(),}){
final _that = this;
switch (_that) {
case Patch_Tabs() when tabs != null:
return tabs(_that);case Patch_Rows() when rows != null:
return rows(_that);case Patch_Details() when details != null:
return details(_that);case Patch_Notice() when notice != null:
return notice(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( Patch_Tabs value)  tabs,required TResult Function( Patch_Rows value)  rows,required TResult Function( Patch_Details value)  details,required TResult Function( Patch_Notice value)  notice,}){
final _that = this;
switch (_that) {
case Patch_Tabs():
return tabs(_that);case Patch_Rows():
return rows(_that);case Patch_Details():
return details(_that);case Patch_Notice():
return notice(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( Patch_Tabs value)?  tabs,TResult? Function( Patch_Rows value)?  rows,TResult? Function( Patch_Details value)?  details,TResult? Function( Patch_Notice value)?  notice,}){
final _that = this;
switch (_that) {
case Patch_Tabs() when tabs != null:
return tabs(_that);case Patch_Rows() when rows != null:
return rows(_that);case Patch_Details() when details != null:
return details(_that);case Patch_Notice() when notice != null:
return notice(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( List<Tab> field0)?  tabs,TResult Function( RowsView field0)?  rows,TResult Function( Details? field0)?  details,TResult Function( Text? field0)?  notice,required TResult orElse(),}) {final _that = this;
switch (_that) {
case Patch_Tabs() when tabs != null:
return tabs(_that.field0);case Patch_Rows() when rows != null:
return rows(_that.field0);case Patch_Details() when details != null:
return details(_that.field0);case Patch_Notice() when notice != null:
return notice(_that.field0);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( List<Tab> field0)  tabs,required TResult Function( RowsView field0)  rows,required TResult Function( Details? field0)  details,required TResult Function( Text? field0)  notice,}) {final _that = this;
switch (_that) {
case Patch_Tabs():
return tabs(_that.field0);case Patch_Rows():
return rows(_that.field0);case Patch_Details():
return details(_that.field0);case Patch_Notice():
return notice(_that.field0);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( List<Tab> field0)?  tabs,TResult? Function( RowsView field0)?  rows,TResult? Function( Details? field0)?  details,TResult? Function( Text? field0)?  notice,}) {final _that = this;
switch (_that) {
case Patch_Tabs() when tabs != null:
return tabs(_that.field0);case Patch_Rows() when rows != null:
return rows(_that.field0);case Patch_Details() when details != null:
return details(_that.field0);case Patch_Notice() when notice != null:
return notice(_that.field0);case _:
  return null;

}
}

}

/// @nodoc


class Patch_Tabs extends Patch {
  const Patch_Tabs( List<Tab> field0): _field0 = field0,super._();
  

 final  List<Tab> _field0;
@override List<Tab> get field0 {
  if (_field0 is EqualUnmodifiableListView) return _field0;
  // ignore: implicit_dynamic_type
  return EqualUnmodifiableListView(_field0);
}


/// Create a copy of Patch
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Patch_TabsCopyWith<Patch_Tabs> get copyWith => _$Patch_TabsCopyWithImpl<Patch_Tabs>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Patch_Tabs&&const DeepCollectionEquality().equals(other.field0, _field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,const DeepCollectionEquality().hash(_field0));
}

@override
String toString() {
    return 'Patch.tabs(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $Patch_TabsCopyWith<$Res> implements $PatchCopyWith<$Res> {
  factory $Patch_TabsCopyWith(Patch_Tabs value, $Res Function(Patch_Tabs) _then) = _$Patch_TabsCopyWithImpl;
@useResult
$Res call({
 List<Tab> field0
});




}
/// @nodoc
class _$Patch_TabsCopyWithImpl<$Res>
    implements $Patch_TabsCopyWith<$Res> {
  _$Patch_TabsCopyWithImpl(this._self, this._then);

  final Patch_Tabs _self;
  final $Res Function(Patch_Tabs) _then;

/// Create a copy of Patch
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(Patch_Tabs(
null == field0 ? _self._field0 : field0 // ignore: cast_nullable_to_non_nullable
as List<Tab>,
  ));
}


}

/// @nodoc


class Patch_Rows extends Patch {
  const Patch_Rows(this.field0): super._();
  

@override final  RowsView field0;

/// Create a copy of Patch
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Patch_RowsCopyWith<Patch_Rows> get copyWith => _$Patch_RowsCopyWithImpl<Patch_Rows>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Patch_Rows&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'Patch.rows(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $Patch_RowsCopyWith<$Res> implements $PatchCopyWith<$Res> {
  factory $Patch_RowsCopyWith(Patch_Rows value, $Res Function(Patch_Rows) _then) = _$Patch_RowsCopyWithImpl;
@useResult
$Res call({
 RowsView field0
});




}
/// @nodoc
class _$Patch_RowsCopyWithImpl<$Res>
    implements $Patch_RowsCopyWith<$Res> {
  _$Patch_RowsCopyWithImpl(this._self, this._then);

  final Patch_Rows _self;
  final $Res Function(Patch_Rows) _then;

/// Create a copy of Patch
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(Patch_Rows(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as RowsView,
  ));
}


}

/// @nodoc


class Patch_Details extends Patch {
  const Patch_Details([this.field0]): super._();
  

@override final  Details? field0;

/// Create a copy of Patch
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Patch_DetailsCopyWith<Patch_Details> get copyWith => _$Patch_DetailsCopyWithImpl<Patch_Details>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Patch_Details&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'Patch.details(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $Patch_DetailsCopyWith<$Res> implements $PatchCopyWith<$Res> {
  factory $Patch_DetailsCopyWith(Patch_Details value, $Res Function(Patch_Details) _then) = _$Patch_DetailsCopyWithImpl;
@useResult
$Res call({
 Details? field0
});




}
/// @nodoc
class _$Patch_DetailsCopyWithImpl<$Res>
    implements $Patch_DetailsCopyWith<$Res> {
  _$Patch_DetailsCopyWithImpl(this._self, this._then);

  final Patch_Details _self;
  final $Res Function(Patch_Details) _then;

/// Create a copy of Patch
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? field0 = freezed,}) {
  return _then(Patch_Details(
freezed == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as Details?,
  ));
}


}

/// @nodoc


class Patch_Notice extends Patch {
  const Patch_Notice([this.field0]): super._();
  

@override final  Text? field0;

/// Create a copy of Patch
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$Patch_NoticeCopyWith<Patch_Notice> get copyWith => _$Patch_NoticeCopyWithImpl<Patch_Notice>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is Patch_Notice&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'Patch.notice(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $Patch_NoticeCopyWith<$Res> implements $PatchCopyWith<$Res> {
  factory $Patch_NoticeCopyWith(Patch_Notice value, $Res Function(Patch_Notice) _then) = _$Patch_NoticeCopyWithImpl;
@useResult
$Res call({
 Text? field0
});




}
/// @nodoc
class _$Patch_NoticeCopyWithImpl<$Res>
    implements $Patch_NoticeCopyWith<$Res> {
  _$Patch_NoticeCopyWithImpl(this._self, this._then);

  final Patch_Notice _self;
  final $Res Function(Patch_Notice) _then;

/// Create a copy of Patch
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? field0 = freezed,}) {
  return _then(Patch_Notice(
freezed == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as Text?,
  ));
}


}

// dart format on
