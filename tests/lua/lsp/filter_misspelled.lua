-- expect: undefined-field
return daw.scene({
	filter = daw.filter.lowpas({ cutoff = 2000 }),
})
